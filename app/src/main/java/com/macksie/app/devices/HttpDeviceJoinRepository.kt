package com.macksie.app.devices

import android.util.Base64
import com.macksie.app.auth.ApiClient
import com.macksie.app.auth.SessionManager
import com.macksie.app.security.DeviceKeyManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The real [DeviceJoinRepository]: the door roads and the account
 * roads on the home Core.
 *
 * - `POST /api/v1/door/device-join` — unauthenticated, like the
 *   activation door: this device's EC public key, its class, its
 *   name. The answer carries the code to show and the poll secret
 *   only this device holds.
 * - `POST /api/v1/door/device-join/poll` — the same pair of facts;
 *   an approval carries the first session, which is established
 *   here so the app lands signed in.
 * - The approval side rides the member's session: the pending
 *   list, the device list, approve (signed), deny, revoke.
 *
 * The grant signature: this device's EC key signs the Core's
 * canonical join bytes (SHA256withECDSA, the [DeviceKeyManager]
 * primitive — the same signature shape the refresh road uses),
 * carried base64, no wrap — the encoding the device public key
 * itself travels in.
 */
class HttpDeviceJoinRepository(
    private val api: ApiClient,
    private val sessionManager: SessionManager,
    private val deviceClass: String,
    private val deviceName: String,
) : DeviceJoinRepository {

    class DeviceFailure(message: String) : Exception(message)

    override suspend fun startJoin(): DeviceJoinStart {
        DeviceKeyManager.ensureKeyPair()
        val json = try {
            api.post(
                "/api/v1/door/device-join",
                JSONObject()
                    .put("device_pubkey", DeviceKeyManager.publicKeyBase64())
                    .put("class", deviceClass)
                    .put("name", deviceName),
            )
        } catch (e: ApiClient.ApiException) {
            throw DeviceFailure(e.message ?: "Macksie could not reach the server. Check your connection and try again.")
        }
        return DevicesWire.parseStart(json)
    }

    override suspend fun pollJoin(start: DeviceJoinStart): JoinPoll {
        val json = try {
            api.post(
                "/api/v1/door/device-join/poll",
                JSONObject()
                    .put("join_id", start.joinId)
                    .put("poll_secret", start.pollSecret),
            )
        } catch (e: ApiClient.ApiException) {
            throw DeviceFailure(e.message ?: "Macksie could not reach the server. Check your connection and try again.")
        }
        val poll = DevicesWire.parsePoll(json)
        if (poll.status == JoinStatus.APPROVED && poll.session != null) {
            sessionManager.establish(poll.session)
        }
        return poll
    }

    override suspend fun devices(): List<MemberDevice> =
        DevicesWire.parseDevices(authedRequest("GET", "/api/v1/accounts/devices", null))

    override suspend fun pendingJoins(): List<PendingJoin> =
        DevicesWire.parsePending(authedRequest("GET", "/api/v1/accounts/devices/pending", null))

    override suspend fun approve(join: PendingJoin) {
        val code = join.userCode.trim()
        // The Core's canonical bytes (device_join_signed_bytes):
        // the tag, the join id, the NEW device's public key, the
        // code. Anything else signed is a refusal at the Core.
        val signature = Base64.encodeToString(
            DeviceKeyManager.sign(
                DevicesWire.grantSignedBytes(join.joinId, join.devicePubkey, code),
            ),
            Base64.NO_WRAP,
        )
        authedRequest(
            "POST",
            "/api/v1/accounts/devices/approve",
            JSONObject().put("user_code", code).put("signature", signature),
        )
    }

    override suspend fun deny(userCode: String) {
        authedRequest(
            "POST",
            "/api/v1/accounts/devices/deny",
            JSONObject().put("user_code", userCode.trim()),
        )
    }

    override suspend fun revoke(deviceId: String) {
        authedRequest(
            "POST",
            "/api/v1/accounts/devices/revoke",
            JSONObject().put("device_id", deviceId),
        )
    }

    /** The session-carrying transport, in the house shape (BondRepository). */
    private suspend fun authedRequest(
        method: String,
        path: String,
        payload: JSONObject?,
    ): JSONObject {
        val session = sessionManager.current()
            ?: throw DeviceFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(api.baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { stream ->
                        stream.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw DeviceFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } finally {
                connection.disconnect()
            }
        }
    }
}
