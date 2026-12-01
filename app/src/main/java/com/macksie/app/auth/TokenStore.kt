package com.macksie.app.auth

import android.content.Context
import com.macksie.app.security.KeystoreCrypto

/**
 * Persists the refresh side of a session. The access token never touches
 * disk (memory only, per the brief); the refresh token is stored
 * AES/GCM-wrapped by the Android Keystore (see [KeystoreCrypto]).
 *
 * Plaintext format inside the wrap: account|family|refreshToken|refreshExpiry
 * (tokens are base64url, so '|' never appears inside a field).
 */
class TokenStore(context: Context) {

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun save(session: Session) {
        val t = session.tokens
        val plain = listOf(
            session.accountName,
            t.familyId,
            t.refreshToken,
            t.refreshExpiresAtMillis.toString(),
        ).joinToString("|")
        prefs.edit()
            .putString(KEY_REFRESH_BLOB, KeystoreCrypto.encrypt(plain.toByteArray(Charsets.UTF_8)))
            .apply()
    }

    /** The persisted refresh grant, or null if none / unreadable / corrupt. */
    fun load(): StoredRefresh? {
        val blob = prefs.getString(KEY_REFRESH_BLOB, null) ?: return null
        return try {
            val parts = String(KeystoreCrypto.decrypt(blob), Charsets.UTF_8).split("|")
            require(parts.size == 4)
            StoredRefresh(
                accountName = parts[0],
                familyId = parts[1],
                refreshToken = parts[2],
                refreshExpiresAtMillis = parts[3].toLong(),
            )
        } catch (e: Exception) {
            clear()
            null
        }
    }

    fun clear() {
        prefs.edit().remove(KEY_REFRESH_BLOB).apply()
    }

    data class StoredRefresh(
        val accountName: String,
        val familyId: String,
        val refreshToken: String,
        val refreshExpiresAtMillis: Long,
    )

    private companion object {
        const val PREFS = "macksie.session"
        const val KEY_REFRESH_BLOB = "refresh_blob_v1"
    }
}
