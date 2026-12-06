package com.macksie.home

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.macksie_core_ffi.isCoreRunning

/** Where this phone's own embedded Core listens. */
const val EMBEDDED_CORE_URL = "http://127.0.0.1:7331"

/**
 * Central app state for the Macksie Companion. Talks to the Core HTTP API —
 * by default the phone's own embedded Core (started by
 * [MacksieCoreForegroundService]), falling back to a configured remote node
 * URL. Every snapshot field comes straight from the Core's API; nothing is
 * guessed, and an endpoint that fails keeps its last honest value plus an
 * error in [lastRefreshError].
 */
class MacksieRepository(context: Context, private val device: DeviceIdentity) {
    private val preferences: SharedPreferences = context.getSharedPreferences(
        "macksie_android_settings",
        Context.MODE_PRIVATE,
    )

    /** URL of the Core the UI talks to. Persisted; defaults to embedded. */
    var coreUrl by mutableStateOf(
        preferences.getString("core_url", EMBEDDED_CORE_URL).orEmpty(),
    )
        private set

    var coreInfo by mutableStateOf<CoreInfo?>(null)
        private set

    var relationships by mutableStateOf<List<KinRelationship>>(emptyList())
        private set

    var grants by mutableStateOf<List<KinGrant>>(emptyList())
        private set

    var delivery by mutableStateOf<KinDeliveryStatus?>(null)
        private set

    var devices by mutableStateOf<List<TrustedDevice>>(emptyList())
        private set

    var notifications by mutableStateOf<List<MacksieNotification>>(emptyList())
        private set

    var messages by mutableStateOf<List<StoredMessage>>(emptyList())
        private set

    var vaultFiles by mutableStateOf<List<VaultFile>>(emptyList())
        private set

    var album by mutableStateOf<PrivateAlbum?>(null)
        private set

    var privateAlbums by mutableStateOf<List<PrivateAlbum>>(emptyList())
        private set

    /** Grant IDs this device revoked locally; the ledger keeps the grant row. */
    var locallyRevokedGrantIds by mutableStateOf<Set<String>>(emptySet())
        private set

    /** Pairing code the phone's own embedded Core is currently showing. */
    var ownPairingCode by mutableStateOf<PairingCode?>(null)
        private set

    /** Identities this phone has successfully paired to. */
    var pairedIdentity by mutableStateOf(device.pairedIdentity)
        private set

    /** Last overall refresh error (a transient message, not alarm state). */
    var lastRefreshError by mutableStateOf<String?>(null)
        private set

    var busy by mutableStateOf(false)
        private set

    /** Notify UI of the phone's own Core lifecycle (embedded vs fallback). */
    val coreStatusEvents = MutableSharedFlow<String>(extraBufferCapacity = 1)

    val isEmbeddedCoreRunning: Boolean
        get() = runCatching { isCoreRunning() }.getOrDefault(false)

    val usingEmbeddedCore: Boolean
        get() = coreUrl.trim().trimEnd('/') == EMBEDDED_CORE_URL

    fun client(): MacksieClient = MacksieClient(coreUrl, device)

    fun updateCoreUrl(url: String) {
        val normalized = url.trim().trimEnd('/')
        coreUrl = normalized
        preferences.edit().putString("core_url", normalized).apply()
        coreInfo = null
    }

    fun resetToEmbeddedCore() {
        updateCoreUrl(EMBEDDED_CORE_URL)
    }

    /** Reconnects to the currently configured Core and pulls everything. */
    suspend fun connect(): String = withContext(Dispatchers.IO) {
        val info = client().connect()
        coreInfo = info
        refreshAll()
        if (usingEmbeddedCore) {
            "Connected to this phone's Core (${info.identity})"
        } else {
            "Connected to remote node ${info.identity}"
        }
    }

    /**
     * Same as [connect], but retries while the embedded Core is still
     * binding its loopback listener, so the dashboard never races the
     * foreground service on cold start.
     */
    suspend fun connectWithRetry(): String = withContext(Dispatchers.IO) {
        var lastError: Exception? = null

        for (attempt in 0 until 8) {
            try {
                return@withContext connect()
            } catch (error: Exception) {
                lastError = error
            }

            if (!usingEmbeddedCore) {
                break
            }

            delay(600L)
        }

        throw lastError ?: error("Could not reach Core at $coreUrl")
    }

    /** Pairs this phone to the Core at [coreUrl] with a 6-digit [code]. */
    suspend fun pair(code: String): String {
        val trusted = client().pair(code)
        pairedIdentity = device.pairedIdentity
        refreshAll()
        return "${trusted.deviceName} is now trusted by ${trusted.identity}"
    }

    /** Starts a pairing window on the phone's own embedded Core. */
    suspend fun startOwnPairing(): String = withContext(Dispatchers.IO) {
        val client = MacksieClient(EMBEDDED_CORE_URL, device)
        ownPairingCode = client.startPairing()
        "Pairing code ${ownPairingCode?.code.orEmpty()} is ready on this phone"
    }

    /** Pulls every list the dashboard renders; each endpoint fails independently. */
    suspend fun refreshAll() {
        lastRefreshError = null
        val client = client()

        runCatching { client.connect() }.onSuccess {
            coreInfo = it
        }

        runCatching { client.listRelationships() }.onSuccess {
            relationships = it
        }.onFailure {
            lastRefreshError = "relationships: ${it.message}"
        }

        runCatching { client.listGrants() }.onSuccess {
            grants = it
        }

        runCatching { client.deliveryStatus() }.onSuccess {
            delivery = it
        }

        runCatching { client.listTrustedDevices() }.onSuccess {
            devices = it
        }

        runCatching { client.listNotifications() }.onSuccess {
            notifications = it
        }

        runCatching { client.listMessages() }.onSuccess {
            messages = it
        }

        runCatching { client.listFiles() }.onSuccess {
            vaultFiles = it
        }

        runCatching { client.readPrivateTestAlbum() }.onSuccess {
            album = it
        }

        runCatching { client.listPrivateAlbums() }.onSuccess {
            privateAlbums = it
        }
    }

    suspend fun sendMessage(body: String): String {
        val stored = client().sendMessage(body)
        refreshAll()
        return "Signed message accepted: ${stored.messageId.take(8)}"
    }

    suspend fun sendFederatedMessage(toIdentity: String, body: String): String {
        val sentTo = client().sendFederatedMessage(toIdentity, body)
        refreshAll()
        return "Message relayed to $sentTo"
    }

    suspend fun proposeRelationship(recipientIdentity: String, label: String): String {
        val response = client().proposeRelationship(recipientIdentity, label)
        val delivered = response.optString("delivered", "unknown")
        refreshAll()
        return if (delivered == "local") {
            "Relationship proposed to $recipientIdentity (same Core)"
        } else {
            "Proposal $delivered to $recipientIdentity"
        }
    }

    suspend fun respondRelationship(
        relationshipId: String,
        label: String,
        accepted: Boolean,
    ): String {
        val response = client().respondRelationship(relationshipId, label, accepted)
        val delivered = response.optString("delivered", "unknown")
        refreshAll()
        return if (accepted) {
            "Relationship accepted (response $delivered)"
        } else {
            "Relationship declined (response $delivered)"
        }
    }

    suspend fun endRelationship(relationshipId: String): String {
        val response = client().endRelationship(relationshipId)
        val delivered = response.optString("delivered", "unknown")
        refreshAll()
        return "Relationship ended (ending $delivered)"
    }

    suspend fun issueGrant(
        audienceIdentity: String,
        capability: String,
        resourceId: String,
        ttlSeconds: Long? = null,
    ): String {
        val response = client().issueGrant(audienceIdentity, capability, resourceId, ttlSeconds)
        val delivered = response.optString("delivered", "unknown")
        refreshAll()
        return "Grant $delivered (${capabilityDisplayName(capability)})"
    }

    suspend fun revokeGrant(grantId: String): String {
        val response = client().revokeGrant(grantId)
        val delivered = response.optString("delivered", "unknown")
        locallyRevokedGrantIds = locallyRevokedGrantIds + grantId
        refreshAll()
        return if (delivered == "queued") {
            "Revocation queued — waiting for the offline peer"
        } else {
            "Grant revoked (revocation $delivered)"
        }
    }

    suspend fun grantTestAlbumAccess(): String {
        client().grantTestAlbumAccess()
        refreshAll()
        return "Kin granted this phone read access to the private test album"
    }

    suspend fun createPrivateAlbum(title: String, fileIds: List<String>): String {
        val album = client().createPrivateAlbum(title, fileIds)
        refreshAll()
        return "Created ${album.title}. It remains private until an exact Kin grant is issued."
    }

    suspend fun grantPrivateAlbum(album: PrivateAlbum, audienceIdentity: String): String =
        issueGrant(
            audienceIdentity = audienceIdentity,
            capability = "PicAlbumRead",
            resourceId = "pic.album/${album.albumId}",
        )

    suspend fun markNotificationRead(id: String) {
        client().markNotificationRead(id)
        refreshAll()
    }

    suspend fun uploadVaultFile(
        fileName: String,
        contentType: String,
        bytes: ByteArray,
    ): String {
        client().uploadFile(fileName, contentType, bytes)
        refreshAll()
        return "Uploaded $fileName to your private Vault"
    }

    /** Honest per-person label for the Manor screen, per KIN_APP_V1. */
    fun syncLabelFor(myIdentity: String, relationship: KinRelationship): String {
        if (relationship.isEnded) {
            return "Ended"
        }

        val peer = relationship.otherLabel(myIdentity)

        if (relationship.isProposed) {
            // If this identity proposed, the peer hasn't answered yet.
            return "Waiting for $peer"
        }

        if (relationship.isActive) {
            val peerPending = delivery?.pendingTo(relationship.otherIdentity(myIdentity))
                .orEmpty()

            val revocationPending = peerPending.any { it.isRevocation }
            if (revocationPending) {
                return "Revocation waiting for offline peer"
            }

            if (peerPending.isNotEmpty()) {
                return "Waiting for $peer"
            }

            val deviceCount = devices.size
            return when (deviceCount) {
                0 -> "On this device"
                1 -> "On this device"
                else -> "Synced to $deviceCount trusted devices"
            }
        }

        return relationship.state
    }

    fun isGrantLocallyRevoked(grant: KinGrant): Boolean =
        grant.grantId in locallyRevokedGrantIds

    /** Grants this phone has revoked but whose revocation hasn't reached the peer. */
    fun pendingRevocations(): List<KinOutboxEntry> =
        delivery?.pendingEntries?.filter { it.isRevocation }.orEmpty()

    fun refreshAsync(scope: CoroutineScope) {
        scope.launch {
            runCatching { refreshAll() }
        }
    }

    /** Runs [block] with [busy] set so the UI can disable buttons honestly. */
    fun busyRun(scope: CoroutineScope, block: suspend () -> String, onResult: (String) -> Unit) {
        scope.launch {
            busy = true
            onResult(
                try {
                    block()
                } catch (error: Exception) {
                    "Error: ${error.message ?: "Unknown error"}"
                } finally {
                    busy = false
                },
            )
        }
    }
}

/** Resolves the *other* party's identity for a relationship, from my side. */
fun KinRelationship.otherIdentity(myIdentity: String): String =
    if (myIdentity == partyAIdentity) partyBIdentity else partyAIdentity
