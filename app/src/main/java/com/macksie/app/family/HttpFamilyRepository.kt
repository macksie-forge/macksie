package com.macksie.app.family

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The real [FamilyRepository]: the family roads on the home
 * Core, every one riding the member's session — the session
 * names the parent, so a body names only the child. After every
 * change the family is read back whole (the house pattern: the
 * Core's record is the truth, the phone holds no copy).
 */
class HttpFamilyRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : FamilyRepository {

    class FamilyFailure(message: String) : Exception(message)

    override suspend fun family(): FamilyView =
        FamilyWire.parseFamily(request("GET", "/api/v1/accounts/family", null))

    override suspend fun bringIn(childName: String, birthYear: Int, attested: Boolean): FamilyBringIn {
        if (!attested) throw FamilyFailure("The attestation must be spoken: say YES first.")
        val json = request(
            "POST",
            "/api/v1/accounts/family/bring-in",
            JSONObject()
                .put("child_name", childName.trim())
                .put("birth_year", birthYear)
                .put("attestation", true),
        )
        // The Core answers like an invite (IssuedInvite): the
        // child's name, their single-use code, its expiry in ms.
        return FamilyBringIn(
            child = json.optString("invitee").ifBlank { json.optString("child") }
                .ifBlank { childName.trim() },
            code = json.optString("code"),
            expiresAtMillis = json.optLong("code_expires_at_ms")
                .takeIf { it > 0 } ?: json.optLong("expires_at_ms"),
        )
    }

    override suspend fun link(childName: String, attested: Boolean): FamilyView {
        if (!attested) throw FamilyFailure("The attestation must be spoken: say YES first.")
        request(
            "POST",
            "/api/v1/accounts/family/link",
            JSONObject()
                .put("child", childName.trim())
                .put("attestation", true),
        )
        return family()
    }

    override suspend fun unlink(childName: String): FamilyView {
        request(
            "POST",
            "/api/v1/accounts/family/unlink",
            JSONObject().put("child", childName.trim()),
        )
        return family()
    }

    override suspend fun graduate(childName: String): FamilyView {
        request(
            "POST",
            "/api/v1/accounts/family/graduate",
            JSONObject().put("child", childName.trim()),
        )
        return family()
    }

    override suspend fun acceptGraduation(): FamilyView {
        request("POST", "/api/v1/accounts/family/graduate/accept", JSONObject())
        return family()
    }

    /** The session-carrying transport, in the house shape (BondRepository). */
    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw FamilyFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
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
                    throw FamilyFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } finally {
                connection.disconnect()
            }
        }
    }
}
