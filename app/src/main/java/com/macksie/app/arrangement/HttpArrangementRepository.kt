package com.macksie.app.arrangement

import com.macksie.app.auth.SessionManager
import com.macksie.app.security.DeviceKeyManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** The arrangement road over the member session (the
 *  HttpBoardsRepository transport idiom).
 *
 *  WAVE 3: the read carries this phone's device key when
 *  the phone holds one — derived from its own device
 *  public key the Core's own way ([PhoneDeviceKey]) — and
 *  the Core answers the device view: the effective truth
 *  under `arrangement`, the shared truth under `shared`,
 *  the standing copy under `device`. When the phone holds
 *  no key (it has not joined; its key store holds no device
 *  key) the read carries no key at all and answers the
 *  shared arrangement exactly as it always has — the
 *  fallback is a requirement, not an error state. */
class HttpArrangementRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
    private val deviceKeyProvider: () -> String? = {
        runCatching {
            PhoneDeviceKey.derive(DeviceKeyManager.publicKeyBase64())
        }.getOrNull()
    },
) : ArrangementRepository {

    override suspend fun arrangement(): Arrangement = deviceView().effective

    override suspend fun deviceView(): ArrangementDeviceView {
        val key = runCatching { deviceKeyProvider() }.getOrNull()
            ?.trim()?.ifBlank { null }
        val path = if (key == null) {
            "/api/v1/arrangement"
        } else {
            "/api/v1/arrangement?device=" + URLEncoder.encode(key, "UTF-8")
        }
        return ArrangementWire.parseDeviceView(request("GET", path))
    }

    private suspend fun request(method: String, path: String): JSONObject =
        withContext(Dispatchers.IO) {
            val session = sessionManager.current() ?: throw IOException("No session.")
            val connection =
                (URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = 10_000
                    readTimeout = 15_000
                    setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                }
            try {
                val status = connection.responseCode
                val text = (if (status in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes()?.toString(Charsets.UTF_8) ?: ""
                if (status !in 200..299) {
                    val sentence = runCatching { JSONObject(text.trim()) }
                        .getOrNull()?.optString("error")?.ifBlank { null }
                        ?: text.trim().ifBlank { "The server said no." }
                    throw IOException(sentence)
                }
                val trimmed = text.trim()
                if (trimmed.isBlank()) JSONObject() else JSONObject(trimmed)
            } finally {
                connection.disconnect()
            }
        }
}
