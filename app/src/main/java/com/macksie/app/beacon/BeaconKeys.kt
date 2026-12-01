package com.macksie.app.beacon

import android.content.Context
import com.macksie.app.security.KeystoreCrypto
import java.security.SecureRandom
import java.util.Base64
import java.util.UUID

/**
 * The phone's beacon keys: an Ed25519 seed and an X25519 private key,
 * minted once on this device and kept the way every other small secret
 * in the app is kept — the raw bytes exist only inside a
 * [KeystoreCrypto]-wrapped blob in private preferences (the same
 * pattern as the SQLCipher key in DbKeyProvider). A stable device id
 * is minted beside them: the mesh names a device separately from the
 * member it speaks for, and this string is that name.
 *
 * These keys are deliberately NOT the activation device key: that one
 * is an EC key in the Android Keystore, bound to session refresh. The
 * mesh speaks Ed25519/X25519 (core/src/crypto.rs), so the beacon
 * carries its own pair, born for this one purpose.
 */
class BeaconKeysProvider(context: Context) {

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** The beacon's key material and this device's mesh name. */
    class Material(
        val keys: BeaconIdentityKeys,
        val deviceId: String,
    )

    private var cached: Material? = null

    /** Returns the beacon material, minting and persisting it on first call. */
    @Synchronized
    fun material(): Material {
        cached?.let { return it }
        prefs.getString(KEY_BLOB, null)?.let { blob ->
            try {
                val parts = String(KeystoreCrypto.decrypt(blob), Charsets.UTF_8).split(".")
                if (parts.size == 3) {
                    val material = Material(
                        keys = BeaconIdentityKeys(
                            signingSeed = Base64.getDecoder().decode(parts[0]),
                            exchangePrivate = Base64.getDecoder().decode(parts[1]),
                        ),
                        deviceId = parts[2],
                    )
                    cached = material
                    return material
                }
            } catch (error: Exception) {
                // Wrapped blob unreadable (keystore reset / corruption):
                // mint fresh, like DbKeyProvider does. The old beacon
                // identity is lost with it — the mesh will simply meet
                // this phone as a new device.
            }
        }
        val random = SecureRandom()
        val seed = ByteArray(32).also { random.nextBytes(it) }
        val exchange = ByteArray(32).also { random.nextBytes(it) }
        val deviceId = UUID.randomUUID().toString()
        val plain = listOf(
            Base64.getEncoder().encodeToString(seed),
            Base64.getEncoder().encodeToString(exchange),
            deviceId,
        ).joinToString(".")
        prefs.edit()
            .putString(KEY_BLOB, KeystoreCrypto.encrypt(plain.toByteArray(Charsets.UTF_8)))
            .apply()
        val material = Material(BeaconIdentityKeys(seed, exchange), deviceId)
        cached = material
        return material
    }

    /** Whether this member's beacon calls out, remembered across restarts. */
    var sendingEnabled: Boolean
        get() = prefs.getBoolean(KEY_SENDING, false)
        set(value) {
            prefs.edit().putBoolean(KEY_SENDING, value).apply()
        }

    private companion object {
        const val PREFS = "macksie.beacon"
        const val KEY_BLOB = "beacon_keys_blob_v1"
        const val KEY_SENDING = "beacon_sending_v1"
    }
}
