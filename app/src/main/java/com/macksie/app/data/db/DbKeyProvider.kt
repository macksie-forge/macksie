package com.macksie.app.data.db

import android.content.Context
import com.macksie.app.security.KeystoreCrypto
import java.security.SecureRandom

/**
 * The SQLCipher key: 32 random bytes generated on first run and stored only
 * as a Keystore-wrapped blob (brief §1.5). Honest limit, recorded in the
 * brief: the key must be usable while the phone is locked if messages are
 * to arrive then — this protects against extraction of a seized/lost
 * device, not against a running unlocked phone.
 */
class DbKeyProvider(context: Context) {

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Returns the database key, creating and persisting it on first call. */
    fun key(): ByteArray {
        prefs.getString(KEY_DB_KEY_BLOB, null)?.let { blob ->
            try {
                return KeystoreCrypto.decrypt(blob)
            } catch (e: Exception) {
                // Wrapped blob unreadable (keystore reset / corruption).
                // Fall through and mint a new key; the old DB is lost with
                // it — acceptable at skeleton stage, must be surfaced in UI
                // before real conversations exist.
            }
        }
        val fresh = ByteArray(KEY_BYTES).also { SecureRandom().nextBytes(it) }
        prefs.edit()
            .putString(KEY_DB_KEY_BLOB, KeystoreCrypto.encrypt(fresh))
            .apply()
        return fresh
    }

    private companion object {
        const val PREFS = "macksie.dbkey"
        const val KEY_DB_KEY_BLOB = "db_key_blob_v1"
        const val KEY_BYTES = 32
    }
}
