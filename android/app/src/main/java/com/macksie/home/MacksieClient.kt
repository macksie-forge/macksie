package com.macksie.home

import android.content.Context
import android.os.Build
import android.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.bouncycastle.jce.provider.BouncyCastleProvider
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.nio.charset.StandardCharsets
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.Security
import java.security.Signature
import java.security.spec.PKCS8EncodedKeySpec
import java.util.UUID
import uniffi.macksie_core_ffi.localAuthToken

/**
 * Stock Android only exposes Ed25519 key generation through AndroidKeyStore,
 * which never lets a private key leave the hardware-backed keystore. This
 * v1 identity format needs to persist a portable PKCS#8 key itself, so it
 * needs a real software Ed25519 provider. BouncyCastle is registered under
 * its own name here (displacing Android's stripped-down built-in "BC"
 * provider, which only supports DSA/DH/RSA) so KeyPairGenerator/KeyFactory/
 * Signature("Ed25519", "BC") consistently resolve to a provider that
 * generates and exports real key material, on every Android version.
 */
private object Ed25519Provider {
    val NAME: String = BouncyCastleProvider.PROVIDER_NAME

    init {
        if (Security.getProvider(NAME) !is BouncyCastleProvider) {
            Security.removeProvider(NAME)
            Security.insertProviderAt(BouncyCastleProvider(), 1)
        }
    }
}

data class CoreInfo(
    val identity: String,
    val displayName: String,
    val deviceName: String,
    val deviceType: String,
    val version: String,
)

data class TrustedDevice(
    val identity: String,
    val deviceId: String,
    val deviceName: String,
    val deviceType: String,
    val publicKey: String = "",
    val pairedAtUnix: Long = 0L,
)

data class StoredMessage(
    val messageId: String,
    val body: String,
    val acceptedAtUnix: Long,
)

data class VaultFile(
    val fileId: String,
    val fileName: String,
    val contentType: String,
    val sizeBytes: Long,
    val visibility: String,
    val uploadedAtUnix: Long,
)

data class PrivateAlbum(
    val albumId: String,
    val ownerIdentity: String,
    val title: String,
    val fileIds: List<String> = emptyList(),
    val createdAtUnix: Long = 0L,
)

/** Response of `POST /api/v1/pairing/start` on the phone's own embedded Core. */
data class PairingCode(
    val code: String,
    val expiresAtUnix: Long,
    val oneTime: Boolean,
)

class DeviceIdentity(context: Context) {
    private val preferences = context.getSharedPreferences(
        "macksie_android_device",
        Context.MODE_PRIVATE,
    )

    private val deviceKeyStore = AndroidDeviceKeyStore(context)

    val deviceId: String
        get() {
            val existing = preferences.getString("device_id", null)

            if (existing != null) {
                return existing
            }

            val generated = UUID.randomUUID().toString()

            preferences.edit()
                .putString("device_id", generated)
                .apply()

            return generated
        }

    val deviceName: String
        get() {
            val manufacturer = Build.MANUFACTURER
                .trim()
                .replaceFirstChar { character ->
                    character.uppercase()
                }

            return "$manufacturer ${Build.MODEL}".trim()
        }

    val deviceType: String
        get() = "android"

    val pairedIdentity: String?
        get() = preferences.getString("paired_identity", null)

    init {
        ensureKeyPair()
    }

    fun markPaired(identity: String) {
        preferences.edit()
            .putString("paired_identity", identity)
            .apply()
    }

    fun publicKeyBase64(): String {
        return preferences.getString("public_key", null)
            ?: error("Macksie public key is missing")
    }

    fun sign(message: ByteArray): String {
        val privateKeyBase64 = deviceKeyStore.unwrap()

        val privateKeyBytes = Base64.decode(
            privateKeyBase64,
            Base64.NO_WRAP,
        )

        val privateKey = KeyFactory
            .getInstance("Ed25519", Ed25519Provider.NAME)
            .generatePrivate(
                PKCS8EncodedKeySpec(privateKeyBytes),
            )

        val signature = Signature.getInstance("Ed25519", Ed25519Provider.NAME)

        signature.initSign(privateKey)
        signature.update(message)

        return Base64.encodeToString(
            signature.sign(),
            Base64.NO_WRAP,
        )
    }

    private fun ensureKeyPair() {
        // Migrate legacy plaintext key from SharedPreferences to Keystore wrapping.
        deviceKeyStore.migrateFromPlaintext(preferences)

        // If the key is already wrapped in the Keystore store, we're done.
        if (deviceKeyStore.loadWrappedKey() != null) {
            return
        }

        // No existing key — generate a new Ed25519 key pair.
        val keyPair = KeyPairGenerator
            .getInstance("Ed25519", Ed25519Provider.NAME)
            .generateKeyPair()

        val encodedPublicKey = keyPair.public.encoded

        require(encodedPublicKey.size >= 32) {
            "Invalid Ed25519 public key"
        }

        val rawPublicKey = encodedPublicKey.copyOfRange(
            encodedPublicKey.size - 32,
            encodedPublicKey.size,
        )

        // Wrap the private key with Android Keystore and store the ciphertext.
        val privateKeyBase64 = Base64.encodeToString(
            keyPair.private.encoded,
            Base64.NO_WRAP,
        )
        deviceKeyStore.wrapAndStore(privateKeyBase64)

        // Store the public key in SharedPreferences (not secret).
        preferences.edit()
            .putString(
                "public_key",
                Base64.encodeToString(
                    rawPublicKey,
                    Base64.NO_WRAP,
                ),
            )
            .apply()
    }
}

class MacksieClient(
    baseUrl: String,
    private val device: DeviceIdentity,
) {
    private val baseUrl = baseUrl.trim().trimEnd('/')
    private val isEmbedded = this.baseUrl == EMBEDDED_CORE_URL

    private fun attachLocalAuthorization(connection: HttpURLConnection) {
        if (isEmbedded) {
            connection.setRequestProperty("Authorization", "Bearer ${localAuthToken()}")
        }
    }

    init {
        require(
            this.baseUrl.startsWith("http://") ||
                this.baseUrl.startsWith("https://"),
        ) {
            "Core URL must start with http:// or https://"
        }
    }

    suspend fun connect(): CoreInfo = withContext(Dispatchers.IO) {
        val health = request(
            method = "GET",
            path = "/api/v1/health",
        )

        val pairingInfo = request(
            method = "GET",
            path = "/api/v1/pairing/info",
        )

        CoreInfo(
            identity = pairingInfo.getString("identity"),
            displayName = pairingInfo.getString("display_name"),
            deviceName = pairingInfo.getString("device_name"),
            deviceType = pairingInfo.getString("device_type"),
            version = health.getString("version"),
        )
    }

    suspend fun pair(code: String): TrustedDevice =
        withContext(Dispatchers.IO) {
            require(code.matches(Regex("[0-9]{6}"))) {
                "Enter the six-digit pairing code"
            }

            val info = request(
                method = "GET",
                path = "/api/v1/pairing/info",
            )

            val challenge = request(
                method = "GET",
                path = "/api/v1/pairing/challenge/$code",
            )

            val identity = info.getString("identity")
            val publicKey = device.publicKeyBase64()

            val proof = pairingProof(
                challenge = challenge.getString("challenge"),
                identity = identity,
                deviceId = device.deviceId,
                deviceName = device.deviceName,
                deviceType = device.deviceType,
                publicKey = publicKey,
            )

            val body = JSONObject()
                .put("code", code)
                .put("identity", identity)
                .put("device_id", device.deviceId)
                .put("device_name", device.deviceName)
                .put("device_type", device.deviceType)
                .put("public_key", publicKey)
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = request(
                method = "POST",
                path = "/api/v1/pairing/approve",
                body = body,
            )

            device.markPaired(identity)

            TrustedDevice(
                identity = response.getString("identity"),
                deviceId = response.getString("device_id"),
                deviceName = response.getString("device_name"),
                deviceType = response.getString("device_type"),
            )
        }

    suspend fun sendMessage(bodyText: String): StoredMessage =
        withContext(Dispatchers.IO) {
            require(bodyText.isNotBlank()) {
                "Write a message first"
            }

            val info = request(
                method = "GET",
                path = "/api/v1/pairing/info",
            )

            val identity = info.getString("identity")
            val messageId = UUID.randomUUID().toString()
            val sentAtUnix = System.currentTimeMillis() / 1000L

            val proof = messageProof(
                messageId = messageId,
                identity = identity,
                senderDeviceId = device.deviceId,
                body = bodyText,
                sentAtUnix = sentAtUnix,
            )

            val requestBody = JSONObject()
                .put("protocol_version", 1)
                .put("message_id", messageId)
                .put("identity", identity)
                .put("sender_device_id", device.deviceId)
                .put("body", bodyText)
                .put("sent_at_unix", sentAtUnix)
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = request(
                method = "POST",
                path = "/api/v1/messages",
                body = requestBody,
            )

            StoredMessage(
                messageId = response.getString("message_id"),
                body = response.getString("body"),
                acceptedAtUnix = response.getLong("accepted_at_unix"),
            )
        }

    /**
     * Lists signed posts on this identity's own feed. Only reachable when
     * `baseUrl` is this device's own embedded Core (`127.0.0.1`) — this is
     * the local-only `/api/v1/messages` route, matching "this is my own
     * Manor feed," not a way to read someone else's.
     */
    suspend fun listMessages(): List<StoredMessage> =
        withContext(Dispatchers.IO) {
            val response = requestArray(
                method = "GET",
                path = "/api/v1/messages",
            )

            (0 until response.length()).map { index ->
                val message = response.getJSONObject(index)

                StoredMessage(
                    messageId = message.getString("message_id"),
                    body = message.getString("body"),
                    acceptedAtUnix = message.getLong("accepted_at_unix"),
                )
            }
        }

    /**
     * Asks this phone's own Core to relay a message to a *different*
     * Macksie identity (e.g. "scarlett.macksie.com"), via the Macksie
     * Directory. Requires this device to already be paired and requires
     * the Core to have federation configured (directory_url/public_address).
     */
    suspend fun sendFederatedMessage(
        toIdentity: String,
        bodyText: String,
    ): String =
        withContext(Dispatchers.IO) {
            require(toIdentity.isNotBlank()) {
                "Enter the identity to message"
            }

            require(bodyText.isNotBlank()) {
                "Write a message first"
            }

            val messageId = UUID.randomUUID().toString()
            val sentAtUnix = System.currentTimeMillis() / 1000L

            val proof = relayProof(
                messageId = messageId,
                senderDeviceId = device.deviceId,
                toIdentity = toIdentity,
                body = bodyText,
                sentAtUnix = sentAtUnix,
            )

            val requestBody = JSONObject()
                .put("protocol_version", 1)
                .put("message_id", messageId)
                .put("sender_device_id", device.deviceId)
                .put("to_identity", toIdentity)
                .put("body", bodyText)
                .put("sent_at_unix", sentAtUnix)
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = request(
                method = "POST",
                path = "/api/v1/federation/send",
                body = requestBody,
            )

            response.getString("to_identity")
        }

    /**
     * Lists this identity's Vault through the authenticated owner route when
     * using the embedded Core, or the signed device route for a remote Core.
     */
    suspend fun listFiles(): List<VaultFile> =
        withContext(Dispatchers.IO) {
            if (isEmbedded) {
                return@withContext parseVaultFiles(requestArray("GET", "/api/v1/files"))
            }
            val requestedAtUnix = System.currentTimeMillis() / 1000L

            val proof = fileListProof(
                deviceId = device.deviceId,
                requestedAtUnix = requestedAtUnix,
            )

            val body = JSONObject()
                .put("protocol_version", 1)
                .put("device_id", device.deviceId)
                .put("requested_at_unix", requestedAtUnix)
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = requestArray(
                method = "POST",
                path = "/api/v1/files/list",
                body = body,
            )

            parseVaultFiles(response)
        }

    /**
     * Uploads bytes through the authenticated owner route on the embedded
     * Core, or through the signed device route on a remote Core.
     * `visibility` defaults to "private" — Vault backup that never
     * leaves this identity's own trusted devices. Pass "public" to mark it
     * as a Portrait candidate instead (see [[project-macksie-vision]]).
     * Camera backup and a single manual file pick both call this same
     * function; they differ only in where the bytes come from.
     */
    suspend fun uploadFile(
        fileName: String,
        contentType: String,
        bytes: ByteArray,
        visibility: String = "private",
    ): VaultFile =
        withContext(Dispatchers.IO) {
            require(bytes.isNotEmpty()) {
                "File is empty"
            }

            val contentHash = MessageDigest.getInstance("SHA-256")
                .digest(bytes)
                .joinToString("") { byte -> "%02x".format(byte) }

            val uploadedAtUnix = System.currentTimeMillis() / 1000L

            val proof = fileUploadProof(
                deviceId = device.deviceId,
                fileName = fileName,
                contentType = contentType,
                contentHash = contentHash,
                visibility = visibility,
                uploadedAtUnix = uploadedAtUnix,
            )

            val body = JSONObject()
                .put("protocol_version", 1)
                .put("device_id", device.deviceId)
                .put("file_name", fileName)
                .put("content_type", contentType)
                .put("content_hash", contentHash)
                .put("visibility", visibility)
                .put("uploaded_at_unix", uploadedAtUnix)
                .put(
                    "content_base64",
                    Base64.encodeToString(bytes, Base64.NO_WRAP),
                )
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = if (isEmbedded) {
                request(
                    method = "POST",
                    path = "/api/v1/files",
                    body = JSONObject()
                        .put("file_name", fileName)
                        .put("content_type", contentType)
                        .put("visibility", visibility)
                        .put("content_base64", Base64.encodeToString(bytes, Base64.NO_WRAP)),
                )
            } else {
                request(method = "POST", path = "/api/v1/files/upload", body = body)
            }

            VaultFile(
                fileId = response.getString("file_id"),
                fileName = response.getString("file_name"),
                contentType = response.getString("content_type"),
                sizeBytes = response.getLong("size_bytes"),
                visibility = response.optString("visibility", "private"),
                uploadedAtUnix = response.getLong("uploaded_at_unix"),
            )
        }

    /** Downloads one file's bytes from this identity's Vault. */
    suspend fun downloadFile(fileId: String): Pair<VaultFile, ByteArray> =
        withContext(Dispatchers.IO) {
            if (isEmbedded) {
                val metadata = listFiles().firstOrNull { it.fileId == fileId }
                    ?: error("Unknown Vault file")
                return@withContext metadata to requestBytes(
                    "/api/v1/files/${java.net.URLEncoder.encode(fileId, "UTF-8")}/content",
                )
            }
            val requestedAtUnix = System.currentTimeMillis() / 1000L

            val proof = fileDownloadProof(
                deviceId = device.deviceId,
                fileId = fileId,
                requestedAtUnix = requestedAtUnix,
            )

            val body = JSONObject()
                .put("protocol_version", 1)
                .put("device_id", device.deviceId)
                .put("file_id", fileId)
                .put("requested_at_unix", requestedAtUnix)
                .put(
                    "signature",
                    device.sign(
                        proof.toByteArray(StandardCharsets.UTF_8),
                    ),
                )

            val response = request(
                method = "POST",
                path = "/api/v1/files/download",
                body = body,
            )

            val bytes = Base64.decode(
                response.getString("content_base64"),
                Base64.NO_WRAP,
            )

            val file = VaultFile(
                fileId = fileId,
                fileName = response.getString("file_name"),
                contentType = response.getString("content_type"),
                sizeBytes = response.getLong("size_bytes"),
                visibility = "private",
                uploadedAtUnix = 0L,
            )

            file to bytes
        }

    /** Reads the Kin-gated private interoperability album from a paired Core. */
    suspend fun readPrivateTestAlbum(): PrivateAlbum =
        withContext(Dispatchers.IO) {
            if (isEmbedded) {
                val response = request("GET", "/api/v1/pic/albums/test")
                return@withContext PrivateAlbum(
                    albumId = response.getString("album_id"),
                    ownerIdentity = response.getString("owner_identity"),
                    title = response.getString("title"),
                    fileIds = emptyList(),
                    createdAtUnix = response.optLong("created_at_unix", 0L),
                )
            }
            val requestedAtUnix = System.currentTimeMillis() / 1000L
            val albumId = "maxwell-scarlett-test"
            val proof = albumReadProof(
                deviceId = device.deviceId,
                albumId = albumId,
                requestedAtUnix = requestedAtUnix,
            )
            val body = JSONObject()
                .put("protocol_version", 1)
                .put("device_id", device.deviceId)
                .put("album_id", albumId)
                .put("requested_at_unix", requestedAtUnix)
                .put(
                    "signature",
                    device.sign(proof.toByteArray(StandardCharsets.UTF_8)),
                )
            val response = request(
                method = "POST",
                path = "/api/v1/pic/albums/read",
                body = body,
            )
            PrivateAlbum(
                albumId = response.getString("album_id"),
                ownerIdentity = response.getString("owner_identity"),
                title = response.getString("title"),
                fileIds = response.optJSONArray("file_ids")?.let { array ->
                    (0 until array.length()).map(array::getString)
                } ?: emptyList(),
                createdAtUnix = response.optLong("created_at_unix", 0L),
            )
        }

    /** Lists general private albums owned by this embedded Core. */
    suspend fun listPrivateAlbums(): List<PrivateAlbum> = withContext(Dispatchers.IO) {
        val response = requestArray("GET", "/api/v1/pic/albums")
        (0 until response.length()).map { index ->
            val album = response.getJSONObject(index)
            PrivateAlbum(
                albumId = album.getString("album_id"),
                ownerIdentity = album.getString("owner_identity"),
                title = album.getString("title"),
                fileIds = album.optJSONArray("file_ids")?.let { files ->
                    (0 until files.length()).map(files::getString)
                } ?: emptyList(),
                createdAtUnix = album.optLong("created_at_unix", 0L),
            )
        }
    }

    /** Creates one immutable album catalog entry from explicit private Vault images. */
    suspend fun createPrivateAlbum(title: String, fileIds: List<String>): PrivateAlbum =
        withContext(Dispatchers.IO) {
            val response = request(
                "POST",
                "/api/v1/pic/albums",
                JSONObject()
                    .put("title", title.trim())
                    .put("file_ids", JSONArray(fileIds)),
            )
            PrivateAlbum(
                albumId = response.getString("album_id"),
                ownerIdentity = response.getString("owner_identity"),
                title = response.getString("title"),
                fileIds = response.optJSONArray("file_ids")?.let { files ->
                    (0 until files.length()).map(files::getString)
                } ?: emptyList(),
                createdAtUnix = response.optLong("created_at_unix", 0L),
            )
        }

    // ===== Kin: relationships, grants, delivery status, notifications =====
    // These routes exist on the local router (127.0.0.1:7331) — the phone's
    // own embedded Core. The app manages its own Core's Kin state locally
    // and relies on Core's federation outbox to reach other identities.

    /** Lists devices this Core's owner has paired (`GET /api/v1/trusted-devices`). */
    suspend fun listTrustedDevices(): List<TrustedDevice> =
        withContext(Dispatchers.IO) {
            val response = requestArray(
                method = "GET",
                path = "/api/v1/trusted-devices",
            )

            (0 until response.length()).map { index ->
                val device = response.getJSONObject(index)

                TrustedDevice(
                    identity = device.getString("identity"),
                    deviceId = device.getString("device_id"),
                    deviceName = device.getString("device_name"),
                    deviceType = device.getString("device_type"),
                    publicKey = device.optString("public_key"),
                    pairedAtUnix = device.optLong("paired_at_unix", 0L),
                )
            }
        }

    /** Starts a new pairing window on this Core (`POST /api/v1/pairing/start`). */
    suspend fun startPairing(): PairingCode =
        withContext(Dispatchers.IO) {
            val response = request(
                method = "POST",
                path = "/api/v1/pairing/start",
            )

            PairingCode(
                code = response.getString("code"),
                expiresAtUnix = response.optLong("expires_at_unix", 0L),
                oneTime = response.optBoolean("one_time", true),
            )
        }

    /** Lists this Core's Kin relationships (`GET /api/v1/kin/relationships`). */
    suspend fun listRelationships(): List<KinRelationship> =
        withContext(Dispatchers.IO) {
            val response = requestArray(
                method = "GET",
                path = "/api/v1/kin/relationships",
            )

            (0 until response.length()).map { index ->
                parseRelationship(response.getJSONObject(index))
            }
        }

    /** Proposes a relationship to another identity (`POST /api/v1/kin/relationships`). */
    suspend fun proposeRelationship(
        recipientIdentity: String,
        proposerLabel: String,
    ): JSONObject =
        withContext(Dispatchers.IO) {
            request(
                method = "POST",
                path = "/api/v1/kin/relationships",
                body = JSONObject()
                    .put("recipient_identity", recipientIdentity.trim())
                    .put("proposer_label", proposerLabel.trim()),
            )
        }

    /** Accepts or declines a pending relationship (`POST /api/v1/kin/relationships/respond`). */
    suspend fun respondRelationship(
        relationshipId: String,
        responderLabel: String,
        accepted: Boolean,
    ): JSONObject =
        withContext(Dispatchers.IO) {
            request(
                method = "POST",
                path = "/api/v1/kin/relationships/respond",
                body = JSONObject()
                    .put("relationship_id", relationshipId)
                    .put("responder_label", responderLabel.trim())
                    .put("accepted", accepted),
            )
        }

    /** Ends a relationship (`POST /api/v1/kin/relationships/end`). */
    suspend fun endRelationship(relationshipId: String): JSONObject =
        withContext(Dispatchers.IO) {
            request(
                method = "POST",
                path = "/api/v1/kin/relationships/end",
                body = JSONObject()
                    .put("relationship_id", relationshipId),
            )
        }

    /** Lists every Kin grant in this Core's ledger (`GET /api/v1/kin/grants`). */
    suspend fun listGrants(): List<KinGrant> =
        withContext(Dispatchers.IO) {
            val response = requestArray(
                method = "GET",
                path = "/api/v1/kin/grants",
            )

            (0 until response.length()).map { index ->
                parseGrant(response.getJSONObject(index))
            }
        }

    /** Issues a signed grant from this Core to `audienceIdentity`. */
    suspend fun issueGrant(
        audienceIdentity: String,
        capability: String,
        resourceId: String,
        ttlSeconds: Long? = null,
    ): JSONObject =
        withContext(Dispatchers.IO) {
            request(
                method = "POST",
                path = "/api/v1/kin/grants",
                body = JSONObject()
                    .put("audience_identity", audienceIdentity.trim())
                    .put("capability", capability)
                    .put("resource_id", resourceId.trim())
                    .put("ttl_seconds", ttlSeconds),
            )
        }

    /** Revokes one of this Core's grants (`POST /api/v1/kin/grants/{id}/revoke`). */
    suspend fun revokeGrant(grantId: String): JSONObject =
        withContext(Dispatchers.IO) {
            request(
                method = "POST",
                path = "/api/v1/kin/grants/$grantId/revoke",
            )
        }

    /** Honest outbox state (`GET /api/v1/kin/delivery-status`). */
    suspend fun deliveryStatus(): KinDeliveryStatus =
        withContext(Dispatchers.IO) {
            parseDeliveryStatus(
                request(
                    method = "GET",
                    path = "/api/v1/kin/delivery-status",
                ),
            )
        }

    /** Lists this Core's notifications (`GET /api/v1/notifications`). */
    suspend fun listNotifications(): List<MacksieNotification> =
        withContext(Dispatchers.IO) {
            val response = requestArray(
                method = "GET",
                path = "/api/v1/notifications",
            )

            (0 until response.length()).map { index ->
                parseNotification(response.getJSONObject(index))
            }
        }

    /** Marks one notification read (`POST /api/v1/notifications/{id}/read`). */
    suspend fun markNotificationRead(notificationId: String): MacksieNotification =
        withContext(Dispatchers.IO) {
            parseNotification(
                request(
                    method = "POST",
                    path = "/api/v1/notifications/$notificationId/read",
                ),
            )
        }

    /**
     * Grants this phone's own identity access to the Kin-gated test album on
     * the same Core (`POST /api/v1/kin/test-album/grant`), signing the
     * device proof the LAN route requires. Returns the granted [KinGrant].
     */
    suspend fun grantTestAlbumAccess(): KinGrant =
        withContext(Dispatchers.IO) {
            val requestedAtUnix = System.currentTimeMillis() / 1000L

            val proof = buildString {
                append("""{"protocol_version":1""")
                append(""","device_id":${quote(device.deviceId)}""")
                append(""","requested_at_unix":$requestedAtUnix}""")
            }

            val response = request(
                method = "POST",
                path = "/api/v1/kin/test-album/grant",
                body = JSONObject()
                    .put("protocol_version", 1)
                    .put("device_id", device.deviceId)
                    .put("requested_at_unix", requestedAtUnix)
                    .put(
                        "signature",
                        device.sign(proof.toByteArray(StandardCharsets.UTF_8)),
                    ),
            )

            parseGrant(response)
        }

    private fun request(
        method: String,
        path: String,
        body: JSONObject? = null,
    ): JSONObject {
        val connection = URL("$baseUrl$path")
            .openConnection() as HttpURLConnection

        connection.requestMethod = method
        connection.connectTimeout = 8_000
        connection.readTimeout = 8_000
        connection.setRequestProperty(
            "Accept",
            "application/json",
        )
        attachLocalAuthorization(connection)

        if (body != null) {
            connection.doOutput = true
            connection.setRequestProperty(
                "Content-Type",
                "application/json; charset=utf-8",
            )

            connection.outputStream.use { stream ->
                stream.write(
                    body.toString()
                        .toByteArray(StandardCharsets.UTF_8),
                )
            }
        }

        val responseCode = connection.responseCode

        val responseText = (
            if (responseCode in 200..299) {
                connection.inputStream
            } else {
                connection.errorStream
            }
        )?.bufferedReader()
            ?.use { reader -> reader.readText() }
            .orEmpty()

        connection.disconnect()

        if (responseCode !in 200..299) {
            val errorMessage = runCatching {
                JSONObject(responseText).getString("error")
            }.getOrElse {
                "Core returned HTTP $responseCode"
            }

            error(errorMessage)
        }

        return JSONObject(responseText)
    }

    /** Same request/error handling as [request], for endpoints returning a JSON array. */
    private fun requestArray(
        method: String,
        path: String,
        body: JSONObject? = null,
    ): JSONArray {
        val connection = URL("$baseUrl$path")
            .openConnection() as HttpURLConnection

        connection.requestMethod = method
        connection.connectTimeout = 8_000
        connection.readTimeout = 8_000
        connection.setRequestProperty(
            "Accept",
            "application/json",
        )
        attachLocalAuthorization(connection)

        if (body != null) {
            connection.doOutput = true
            connection.setRequestProperty(
                "Content-Type",
                "application/json; charset=utf-8",
            )

            connection.outputStream.use { stream ->
                stream.write(
                    body.toString()
                        .toByteArray(StandardCharsets.UTF_8),
                )
            }
        }

        val responseCode = connection.responseCode

        val responseText = (
            if (responseCode in 200..299) {
                connection.inputStream
            } else {
                connection.errorStream
            }
        )?.bufferedReader()
            ?.use { reader -> reader.readText() }
            .orEmpty()

        connection.disconnect()

        if (responseCode !in 200..299) {
            val errorMessage = runCatching {
                JSONObject(responseText).getString("error")
            }.getOrElse {
                "Core returned HTTP $responseCode"
            }

            error(errorMessage)
        }

        return JSONArray(responseText)
    }

    private fun requestBytes(path: String): ByteArray {
        val connection = URL("$baseUrl$path").openConnection() as HttpURLConnection
        connection.requestMethod = "GET"
        connection.connectTimeout = 8_000
        connection.readTimeout = 8_000
        attachLocalAuthorization(connection)
        val responseCode = connection.responseCode
        val bytes = if (responseCode in 200..299) {
            connection.inputStream.use { it.readBytes() }
        } else {
            val errorText = connection.errorStream?.bufferedReader()?.use { it.readText() }.orEmpty()
            connection.disconnect()
            val message = runCatching { JSONObject(errorText).getString("error") }
                .getOrElse { "Core returned HTTP $responseCode" }
            error(message)
        }
        connection.disconnect()
        return bytes
    }

    private fun parseVaultFiles(response: JSONArray): List<VaultFile> =
        (0 until response.length()).map { index ->
            val file = response.getJSONObject(index)
            VaultFile(
                fileId = file.getString("file_id"),
                fileName = file.getString("file_name"),
                contentType = file.getString("content_type"),
                sizeBytes = file.getLong("size_bytes"),
                visibility = file.optString("visibility", "private"),
                uploadedAtUnix = file.getLong("uploaded_at_unix"),
            )
        }

    private fun fileListProof(
        deviceId: String,
        requestedAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","device_id":${quote(deviceId)}""")
            append(""","requested_at_unix":$requestedAtUnix}""")
        }
    }

    private fun albumReadProof(
        deviceId: String,
        albumId: String,
        requestedAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","device_id":${quote(deviceId)}""")
            append(""","album_id":${quote(albumId)}""")
            append(""","requested_at_unix":$requestedAtUnix}""")
        }
    }

    private fun fileUploadProof(
        deviceId: String,
        fileName: String,
        contentType: String,
        contentHash: String,
        visibility: String,
        uploadedAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","device_id":${quote(deviceId)}""")
            append(""","file_name":${quote(fileName)}""")
            append(""","content_type":${quote(contentType)}""")
            append(""","content_hash":${quote(contentHash)}""")
            append(""","visibility":${quote(visibility)}""")
            append(""","uploaded_at_unix":$uploadedAtUnix}""")
        }
    }

    private fun fileDownloadProof(
        deviceId: String,
        fileId: String,
        requestedAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","device_id":${quote(deviceId)}""")
            append(""","file_id":${quote(fileId)}""")
            append(""","requested_at_unix":$requestedAtUnix}""")
        }
    }

    private fun pairingProof(
        challenge: String,
        identity: String,
        deviceId: String,
        deviceName: String,
        deviceType: String,
        publicKey: String,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","challenge":${quote(challenge)}""")
            append(""","identity":${quote(identity)}""")
            append(""","device_id":${quote(deviceId)}""")
            append(""","device_name":${quote(deviceName)}""")
            append(""","device_type":${quote(deviceType)}""")
            append(""","public_key":${quote(publicKey)}}""")
        }
    }

    private fun messageProof(
        messageId: String,
        identity: String,
        senderDeviceId: String,
        body: String,
        sentAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","message_id":${quote(messageId)}""")
            append(""","identity":${quote(identity)}""")
            append(""","sender_device_id":${quote(senderDeviceId)}""")
            append(""","body":${quote(body)}""")
            append(""","sent_at_unix":$sentAtUnix}""")
        }
    }

    private fun relayProof(
        messageId: String,
        senderDeviceId: String,
        toIdentity: String,
        body: String,
        sentAtUnix: Long,
    ): String {
        return buildString {
            append("""{"protocol_version":1""")
            append(""","message_id":${quote(messageId)}""")
            append(""","sender_device_id":${quote(senderDeviceId)}""")
            append(""","to_identity":${quote(toIdentity)}""")
            append(""","body":${quote(body)}""")
            append(""","sent_at_unix":$sentAtUnix}""")
        }
    }

    /**
     * Matches serde_json's default string escaping exactly (quote, backslash,
     * and control characters only). This must byte-for-byte match what the
     * Rust side reconstructs when verifying a signature, so it deliberately
     * does not use `org.json.JSONObject.quote`, which also escapes `/` as
     * `\/` — a mismatch that silently invalidates every signed proof
     * containing a slash (base64 data, "image/png" content types, etc).
     */
    private fun quote(value: String): String {
        val builder = StringBuilder(value.length + 2)
        builder.append('"')

        for (character in value) {
            when (character) {
                '"' -> builder.append("\\\"")
                '\\' -> builder.append("\\\\")
                '\n' -> builder.append("\\n")
                '\r' -> builder.append("\\r")
                '\t' -> builder.append("\\t")
                else -> if (character.code < 0x20) {
                    builder.append("\\u")
                    builder.append(character.code.toString(16).padStart(4, '0'))
                } else {
                    builder.append(character)
                }
            }
        }

        builder.append('"')
        return builder.toString()
    }
}
