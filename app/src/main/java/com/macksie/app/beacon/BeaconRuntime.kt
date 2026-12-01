package com.macksie.app.beacon

import android.content.Context
import android.net.wifi.WifiManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.SocketTimeoutException

/** A nearby node the beacon has heard, in the Core's peer-table shape. */
data class HeardPeer(
    val identity: String,
    val deviceId: String,
    /** http(s)://sender-ip:http-port, derived exactly as the Core derives it. */
    val address: String,
    val publicKey: String,
    val exchangePublicKey: String,
    val tlsCertificateSha256: String?,
    val relayPort: Int,
    val lastSeenMillis: Long,
)

/**
 * The beacon itself: ears and voice for mesh presence (core/src/mesh.rs).
 *
 * While running it holds a UDP listener on the announcement port —
 * with the Wi-Fi multicast lock Android asks for before broadcast
 * traffic is delivered reliably — verifies every announcement the way
 * the Core verifies them, and keeps the heard set, pruning anyone
 * silent for 90 seconds, again as the Core does. Every 15 seconds, if
 * the member has lit their beacon, it broadcasts this phone's own
 * signed v3 announcement.
 *
 * The runtime lives as long as the app process once started from the
 * home screen: v1 beaconing is a while-the-app-is-open thing. There is
 * no foreground service and no background calling-out — when Macksie
 * closes, the beacon sleeps. Sending is off until the member lights
 * it in the beacon panel; listening starts with the home screen.
 */
class BeaconRuntime(context: Context, private val keysProvider: BeaconKeysProvider) {

    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val heard = LinkedHashMap<String, HeardPeer>()
    private val heardLock = Any()

    private val _peers = MutableStateFlow<List<HeardPeer>>(emptyList())
    val peers: StateFlow<List<HeardPeer>> = _peers

    private val _sending = MutableStateFlow(keysProvider.sendingEnabled)
    val sending: StateFlow<Boolean> = _sending

    @Volatile
    private var running = false

    @Volatile
    private var identity: String = ""

    private var listenerSocket: DatagramSocket? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private var listenerJob: Job? = null
    private var announcerJob: Job? = null

    /** Starts listening (idempotent). [identity] is the member's name, called out when lit. */
    @Synchronized
    fun start(identity: String) {
        this.identity = identity
        if (running) return
        running = true
        acquireMulticastLock()
        listenerJob = scope.launch { listenLoop() }
        announcerJob = scope.launch { announceLoop() }
    }

    /** Lights or quiets this member's own call-outs; the ears stay open either way. */
    fun setSending(on: Boolean) {
        keysProvider.sendingEnabled = on
        _sending.value = on
    }

    @Synchronized
    fun stop() {
        running = false
        listenerJob?.cancel()
        announcerJob?.cancel()
        listenerSocket?.close()
        listenerSocket = null
        multicastLock?.let { if (it.isHeld) it.release() }
        multicastLock = null
    }

    private fun acquireMulticastLock() {
        try {
            val wifi = appContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            val lock = wifi.createMulticastLock("macksie-beacon")
            lock.setReferenceCounted(false)
            lock.acquire()
            multicastLock = lock
        } catch (error: Exception) {
            // Without the lock some devices still deliver broadcast;
            // the beacon listens on regardless rather than not at all.
        }
    }

    private suspend fun listenLoop() {
        val socket = DatagramSocket(null).apply {
            reuseAddress = true
            broadcast = true
            bind(InetSocketAddress(BeaconCodec.ANNOUNCE_PORT))
            soTimeout = RECEIVE_TIMEOUT_MS
        }
        listenerSocket = socket
        val buffer = ByteArray(BeaconCodec.MAX_ANNOUNCEMENT_BYTES)
        while (running && scope.isActive) {
            val packet = DatagramPacket(buffer, buffer.size)
            try {
                socket.receive(packet)
            } catch (timeout: SocketTimeoutException) {
                pruneStale()
                continue
            } catch (error: Exception) {
                if (!running || socket.isClosed) break
                continue
            }
            val heard = decodeHeard(packet) ?: continue
            synchronized(heardLock) {
                this.heard[heard.identity] = heard
                publishLocked()
            }
        }
    }

    /** Decodes and verifies one datagram; null when the Core would drop it too. */
    private fun decodeHeard(packet: DatagramPacket): HeardPeer? {
        val bytes = packet.data.copyOf(packet.length)
        val announcement = BeaconCodec.decode(bytes) ?: return null
        if (!BeaconCodec.verify(announcement)) return null
        val own = keysProvider.material()
        if (announcement.deviceId == own.deviceId) return null
        val scheme = if (announcement.tlsCertificateSha256 != null) "https" else "http"
        val host = packet.address?.hostAddress ?: return null
        return HeardPeer(
            identity = announcement.identity,
            deviceId = announcement.deviceId,
            address = "$scheme://$host:${announcement.httpPort}",
            publicKey = announcement.publicKey,
            exchangePublicKey = announcement.exchangePublicKey,
            tlsCertificateSha256 = announcement.tlsCertificateSha256,
            relayPort = if (announcement.relayPort == 0) {
                BeaconCodec.RELAY_PORT
            } else {
                announcement.relayPort
            },
            lastSeenMillis = System.currentTimeMillis(),
        )
    }

    private suspend fun announceLoop() {
        val socket = DatagramSocket().apply { broadcast = true }
        try {
            while (running && scope.isActive) {
                if (_sending.value && identity.isNotBlank()) {
                    runCatching { announceOnce(socket) }
                }
                delay(ANNOUNCE_INTERVAL_MS)
            }
        } finally {
            socket.close()
        }
    }

    private fun announceOnce(socket: DatagramSocket) {
        val material = keysProvider.material()
        val announcement = BeaconCodec.buildAnnouncement(
            identity = identity,
            deviceId = material.deviceId,
            httpPort = 0,
            relayPort = BeaconCodec.RELAY_PORT,
            tlsCertificateSha256 = null,
            keys = material.keys,
            announcedAtUnix = System.currentTimeMillis() / 1000,
        )
        val payload = BeaconCodec.encode(announcement)
        val target = InetAddress.getByName(BeaconCodec.ANNOUNCE_ADDRESS)
        socket.send(DatagramPacket(payload, payload.size, target, BeaconCodec.ANNOUNCE_PORT))
    }

    private fun pruneStale() {
        val cutoff = System.currentTimeMillis() - STALE_AFTER_MS
        synchronized(heardLock) {
            val before = heard.size
            heard.entries.removeIf { it.value.lastSeenMillis < cutoff }
            if (heard.size != before) publishLocked()
        }
    }

    private fun publishLocked() {
        _peers.value = heard.values.sortedBy { it.identity }
    }

    private companion object {
        const val ANNOUNCE_INTERVAL_MS: Long = 15_000
        const val STALE_AFTER_MS: Long = 90_000
        const val RECEIVE_TIMEOUT_MS: Int = 5_000
    }
}
