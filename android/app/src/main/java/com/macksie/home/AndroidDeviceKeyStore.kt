package com.macksie.home

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Wraps the device's Ed25519 private key (PKCS#8, Base64-encoded) with a
 * non-exportable Android Keystore AES-256-GCM key.
 *
 * Only the AES-GCM ciphertext and nonce enter app-private SharedPreferences;
 * neither the Keystore key nor the plaintext Ed25519 key is ever written to
 * disk in the clear.
 *
 * ## Migration
 *
 * Legacy installs store the Ed25519 private key as plaintext Base64 in the
 * `macksie_android_device` SharedPreferences under the `private_key` field.
 * [`migrateFromPlaintext`] detects this, wraps the key, and removes the
 * plaintext entry. The migration is idempotent: if the key is already wrapped,
 * it is a no-op.
 */
internal class AndroidDeviceKeyStore(context: Context) {
    private val preferences: SharedPreferences = context.getSharedPreferences(
        PREFERENCES,
        Context.MODE_PRIVATE,
    )

    /**
     * Returns the wrapped private key, or `null` if no key has been stored yet.
     */
    fun loadWrappedKey(): String? = preferences.getString(WRAPPED_PRIVATE_KEY, null)

    /**
     * Stores an encrypted wrapping of [privateKeyBase64] (the Base64-encoded
     * PKCS#8 Ed25519 private key). Overwrites any previous wrapped key.
     */
    fun wrapAndStore(privateKeyBase64: String) {
        val keyStore = loadKeyStore()
        val wrappingKey = keyStore.getKey(KEY_ALIAS, null) as? SecretKey ?: createKey()
        val ciphertext = encrypt(privateKeyBase64, wrappingKey)
        preferences.edit().putString(WRAPPED_PRIVATE_KEY, ciphertext).apply()
    }

    /**
     * Decrypts the wrapped key and returns the plaintext Base64-encoded PKCS#8
     * Ed25519 private key.
     *
     * @throws IllegalStateException if the Keystore key is unavailable or the
     *   ciphertext is corrupt.
     */
    fun unwrap(): String {
        val wrapped = loadWrappedKey()
            ?: error("No wrapped device key; recovery is required")

        val keyStore = loadKeyStore()
        val wrappingKey = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
            ?: error("Macksie device key protection is locked; recovery is required")

        return decrypt(wrapped, wrappingKey)
    }

    /**
     * Migrates a legacy plaintext private key from the [legacyPreferences] into
     * this Keystore-wrapped store. The plaintext entry is removed after a
     * successful wrap.
     *
     * @return `true` if a migration occurred, `false` if the key was already
     *   wrapped or no legacy key existed.
     */
    fun migrateFromPlaintext(legacyPreferences: SharedPreferences): Boolean {
        if (loadWrappedKey() != null) {
            return false
        }

        val plaintext = legacyPreferences.getString(LEGACY_PRIVATE_KEY_FIELD, null)
            ?: return false

        wrapAndStore(plaintext)
        legacyPreferences.edit().remove(LEGACY_PRIVATE_KEY_FIELD).apply()
        return true
    }

    // ── Internal helpers ────────────────────────────────────────────────────

    private fun loadKeyStore(): KeyStore =
        KeyStore.getInstance(KEYSTORE).apply { load(null) }

    private fun createKey(): SecretKey {
        val generator = KeyGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_AES,
            KEYSTORE,
        )
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setRandomizedEncryptionRequired(true)
                .build(),
        )
        return generator.generateKey()
    }

    private fun encrypt(plaintext: String, key: SecretKey): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val input = plaintext.toByteArray(Charsets.UTF_8)
        val ciphertext = cipher.doFinal(input)
        input.fill(0)
        return listOf(
            FORMAT_VERSION,
            Base64.encodeToString(cipher.iv, Base64.NO_WRAP),
            Base64.encodeToString(ciphertext, Base64.NO_WRAP),
        ).joinToString(":")
    }

    private fun decrypt(document: String, key: SecretKey): String {
        val parts = document.split(':')
        require(parts.size == 3 && parts[0] == FORMAT_VERSION) {
            "Unsupported Macksie device key format"
        }
        val nonce = Base64.decode(parts[1], Base64.NO_WRAP)
        require(nonce.size == 12) { "Invalid Macksie device key nonce" }
        val ciphertext = Base64.decode(parts[2], Base64.NO_WRAP)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, nonce))
        val plaintext = cipher.doFinal(ciphertext)
        return try {
            String(plaintext, Charsets.UTF_8)
        } finally {
            plaintext.fill(0)
        }
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val KEY_ALIAS = "macksie.device-identity.wrapper.v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val PREFERENCES = "macksie_device_identity_keys"
        const val WRAPPED_PRIVATE_KEY = "wrapped_private_key"
        const val FORMAT_VERSION = "v1"
        const val LEGACY_PRIVATE_KEY_FIELD = "private_key"
    }
}
