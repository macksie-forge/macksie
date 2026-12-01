package com.macksie.app.auth

import android.util.Base64
import com.macksie.app.security.DeviceKeyManager
import org.json.JSONObject

/**
 * The real [RefreshTransport]: the server's two-step, device-bound
 * refresh (brief §4.4). The server will not rotate a refresh token on
 * the bearer's word alone:
 *
 * 1. `POST /accounts/refresh/challenge` with the refresh token returns
 *    a one-shot nonce (and is where a burned token's reuse is caught —
 *    the family dies server-side before any answer comes back).
 * 2. This device signs the nonce with its Keystore EC key.
 * 3. `POST /accounts/refresh` with token + nonce + signature burns the
 *    presented token and returns its successor in the same family.
 *
 * Any refusal becomes [RefreshRejected], which the session manager
 * treats as "the family is dead; log in again".
 */
class HttpRefreshTransport(
    private val api: ApiClient,
    private val tokenStore: TokenStore,
) : RefreshTransport {

    override suspend fun exchangeRefresh(refreshToken: String): SessionTokens {
        try {
            val challenge = api.post(
                "/api/v1/accounts/refresh/challenge",
                JSONObject().put("refresh_token", refreshToken),
            )
            val nonce = challenge.getString("nonce")
            val nonceBytes = Base64.decode(nonce, Base64.URL_SAFE or Base64.NO_WRAP)
            val signature = DeviceKeyManager.sign(nonceBytes)
            val json = api.post(
                "/api/v1/accounts/refresh",
                JSONObject()
                    .put("refresh_token", refreshToken)
                    .put("nonce", nonce)
                    .put(
                        "signature",
                        Base64.encodeToString(
                            signature,
                            Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING,
                        ),
                    ),
            )
            return json.toSession().tokens
        } catch (e: ApiClient.ApiException) {
            throw RefreshRejected(e.message ?: "The server refused the refresh.")
        }
    }

    override suspend fun revokeFamily(familyId: String) {
        // The server revokes by token, not by family id: present the
        // stored token for this family — burned or not, it still names
        // the family — and the server kills the whole family.
        val stored = tokenStore.load() ?: return
        if (stored.familyId != familyId) return
        runCatching {
            api.post(
                "/api/v1/accounts/logout",
                JSONObject().put("refresh_token", stored.refreshToken),
            )
        }
    }
}
