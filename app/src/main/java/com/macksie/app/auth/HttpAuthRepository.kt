package com.macksie.app.auth

import com.macksie.app.security.DeviceKeyManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import com.macksie.app.wake.WakeCodec
import java.net.HttpURLConnection
import java.net.URL

/**
 * The real [AuthRepository]: the account door in `core/src/accounts.rs`
 * on the server, spoken over [ApiClient]. Same interface and same
 * semantics as the fake it replaces (brief §4.2/§4.4):
 *
 * - `activate` presents name + single-use code; the server burns the
 *   code and returns a 15-minute ticket. No session exists yet.
 * - `completeActivation` sets the first password (policy-checked here
 *   as a courtesy, enforced again server-side), records the backup
 *   email, registers this device's EC public key, and receives the
 *   first session family.
 * - `login` is name + password -> a fresh family.
 * - `logout` revokes the family server-side (best effort) and forgets
 *   everything locally either way.
 */
class HttpAuthRepository(
    private val api: ApiClient,
    private val sessionManager: SessionManager,
    private val tokenStore: TokenStore,
) : AuthRepository {

    override suspend fun activate(
        username: String,
        activationCode: String,
    ): AuthRepository.ActivateResult {
        val name = username.trim().lowercase()
        if (name.isEmpty()) {
            return AuthRepository.ActivateResult.Rejected("A name is required.")
        }
        return try {
            val json = api.post(
                "/api/v1/accounts/activate",
                JSONObject()
                    .put("username", name)
                    .put("code", activationCode.trim()),
            )
            AuthRepository.ActivateResult.Accepted(
                ActivationTicket(
                    accountName = json.getString("account_name"),
                    ticketId = json.getString("ticket"),
                    expiresAtMillis = json.getLong("ticket_expires_at_ms"),
                )
            )
        } catch (e: ApiClient.ApiException) {
            AuthRepository.ActivateResult.Rejected(e.message ?: "Not that word.")
        }
    }

    override suspend fun completeActivation(
        ticket: ActivationTicket,
        newPassword: String,
        backupEmail: String,
        claim: String?,
    ): AuthRepository.CompleteResult {
        PasswordPolicy.check(newPassword, ticket.accountName)?.let {
            return AuthRepository.CompleteResult.Rejected(it)
        }
        if (!EMAIL_SHAPE.matches(backupEmail.trim())) {
            return AuthRepository.CompleteResult.Rejected(
                "That email address does not read true."
            )
        }
        // The device keypair is born here: its public half is what the
        // server records as "the device" and later refresh signatures
        // are checked against.
        DeviceKeyManager.ensureKeyPair()
        return try {
            val body = JSONObject()
                .put("ticket", ticket.ticketId)
                .put("password", newPassword)
                .put("backup_email", backupEmail.trim())
                .put("device_pubkey", DeviceKeyManager.publicKeyBase64())
            // The Granted Bridge: a carried claim rides in only
            // when the new member actually carries one — the field
            // stays absent otherwise, so older roads are untouched.
            claim?.trim()?.takeIf { it.isNotEmpty() }?.let { body.put("claim", it) }
            val json = api.post("/api/v1/accounts/activate/complete", body)
            val session = json.toSession()
            sessionManager.establish(session)
            AuthRepository.CompleteResult.SignedIn(session)
        } catch (e: ApiClient.ApiException) {
            AuthRepository.CompleteResult.Rejected(e.message ?: "The server said no.")
        }
    }

    override suspend fun login(
        username: String,
        password: String
    ): AuthRepository.CompleteResult {
        if (username.isBlank() || password.isEmpty()) {
            return AuthRepository.CompleteResult.Rejected(
                "Name and password are both required."
            )
        }
        return try {
            val json = api.post(
                "/api/v1/accounts/login",
                JSONObject()
                    .put("username", username.trim().lowercase())
                    .put("password", password),
            )
            val session = json.toSession()
            sessionManager.establish(session)
            AuthRepository.CompleteResult.SignedIn(session)
        } catch (e: ApiClient.ApiException) {
            AuthRepository.CompleteResult.Rejected(e.message ?: "The server said no.")
        }
    }

    override suspend fun logout() {
        // Best-effort revocation: present the stored refresh token so
        // the server kills its family. Local forget happens regardless.
        tokenStore.load()?.let { stored ->
            runCatching {
                api.post(
                    "/api/v1/accounts/logout",
                    JSONObject().put("refresh_token", stored.refreshToken),
                )
            }
        }
        sessionManager.logout()
    }

    override suspend fun currentTongue(): Tongue? {
        val json = authedRequest("GET", "/api/v1/accounts/me", null)
        return if (json.isNull("tongue")) null else Tongue.fromCode(json.getString("tongue"))
    }

    override suspend fun setTongue(tongue: Tongue): AuthRepository.TongueResult {
        return try {
            val json = authedRequest(
                "POST",
                "/api/v1/accounts/tongue",
                JSONObject().put("tongue", tongue.code),
            )
            AuthRepository.TongueResult.Spoken(
                Tongue.fromCode(json.optString("tongue")) ?: tongue
            )
        } catch (e: HttpFailure) {
            AuthRepository.TongueResult.Rejected(e.message ?: "The answer was not taken.")
        }
    }

    override suspend fun inviteStanding(): AuthRepository.InviteStanding {
        val json = authedRequest("GET", "/api/v1/accounts/me", null)
        return AuthRepository.InviteStanding(
            used = json.optInt("invites_used"),
            // A founding member's remainder is JSON null: unnumbered.
            left = if (json.isNull("invites_left")) null
            else json.optInt("invites_left"),
        )
    }

    override suspend fun invite(invitee: String): AuthRepository.InviteResult {
        val name = invitee.trim().lowercase()
        if (name.isEmpty()) {
            return AuthRepository.InviteResult.Rejected("A name is required.")
        }
        return try {
            val json = authedRequest(
                "POST",
                "/api/v1/accounts/invite",
                JSONObject().put("invitee", name),
            )
            AuthRepository.InviteResult.Given(
                invitee = json.getString("invitee"),
                code = json.getString("code"),
                expiresAtMillis = json.getLong("code_expires_at_ms"),
            )
        } catch (e: HttpFailure) {
            AuthRepository.InviteResult.Rejected(e.message ?: "The invite was not given.")
        }
    }

    override suspend fun wakeStanding(): AuthRepository.WakeStanding {
        val json = authedRequest("GET", "/api/v1/accounts/me", null)
        val secret = if (json.isNull("wake_secret")) null
            else json.optString("wake_secret").takeIf { it.isNotBlank() }
        // The topic is re-derived here from the secret, by the
        // shared rule — the Core's own `wake_topic` is the
        // fallback for a house that answers without a secret.
        val topic = secret?.let { WakeCodec.topicForSecret(it) }
            ?: if (json.isNull("wake_topic")) null
            else json.optString("wake_topic").takeIf { it.isNotBlank() }
        val baseUrl = if (json.isNull("wake_base_url")) null
            else json.optString("wake_base_url").takeIf { it.isNotBlank() }
        val authToken = if (json.isNull("wake_auth_token")) null
            else json.optString("wake_auth_token").takeIf { it.isNotBlank() }
        return AuthRepository.WakeStanding(secret, topic, baseUrl, authToken)
    }

    /**
     * A request carrying the member's session — the seeds door's
     * transport shape (HttpSeedsRepository), since [ApiClient] speaks
     * only for the unauthenticated door. The access token comes from
     * [SessionManager], which refreshes it when needed; no member
     * name travels in paths or bodies.
     */
    private suspend fun authedRequest(
        method: String,
        path: String,
        payload: JSONObject?,
    ): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(api.baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 10_000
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
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The account door answered $code."
                    throw HttpFailure(code, message)
                }
                JSONObject(text)
            } finally {
                connection.disconnect()
            }
        }
    }

    class HttpFailure(val code: Int, message: String) : Exception(message)

    private companion object {
        val EMAIL_SHAPE = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")
    }
}
