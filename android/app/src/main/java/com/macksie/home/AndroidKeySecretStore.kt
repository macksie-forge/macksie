package com.macksie.home

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.io.File
import java.nio.charset.StandardCharsets
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Protects Core's random wrapping secret with a non-exportable Android
 * Keystore key. Only the AES-GCM ciphertext and nonce enter app-private
 * preferences; neither the Keystore key nor plaintext secret is written to
 * disk. Legacy plaintext Core keys are left untouched for explicit migration.
 */
internal class AndroidKeySecretStore(private val context: Context) {
    private val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

    /**
     * Returns a host-protected secret for encrypted/new key files. A legacy
     * plaintext `keys.json` returns null so startup remains compatible and no
     * identity-changing migration can happen silently.
     */
    fun secretForCoreStart(): String? {
        val wrapped = preferences.getString(WRAPPED_SECRET, null)
        val keyStore = loadKeyStore()

        if (wrapped != null) {
            val key = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
                ?: error("Macksie key protection is locked; recovery is required")
            return decrypt(wrapped, key)
        }

        val keyFile = File(context.filesDir, "keys.json")
        if (keyFile.exists()) {
            val version = keyFile.bufferedReader().useLines { lines ->
                lines.take(8)
                    .mapNotNull { line ->
                        Regex("\\\"version\\\"\\s*:\\s*(\\d+)")
                            .find(line)
                            ?.groupValues
                            ?.get(1)
                            ?.toIntOrNull()
                    }
                    .firstOrNull()
            }
            if (version == 2) {
                error("Encrypted Macksie keys have no Keystore secret; recovery is required")
            }
            return null
        }

        return createAndStoreSecret(keyStore)
    }

    /** Explicit user-authorized migration path for a legacy plaintext file. */
    fun secretForExplicitProtection(): String {
        secretForCoreStart()?.let { return it }
        val keyStore = loadKeyStore()
        return createAndStoreSecret(keyStore)
    }

    private fun createAndStoreSecret(keyStore: KeyStore): String {
        val key = keyStore.getKey(KEY_ALIAS, null) as? SecretKey ?: createKey()
        val randomSecret = ByteArray(32).also(SecureRandom()::nextBytes)
        val secret = Base64.encodeToString(randomSecret, Base64.NO_WRAP)
        randomSecret.fill(0)
        preferences.edit().putString(WRAPPED_SECRET, encrypt(secret, key)).apply()
        return secret
    }

    private fun loadKeyStore(): KeyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }

    private fun createKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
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

    private fun encrypt(secret: String, key: SecretKey): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val plaintext = secret.toByteArray(StandardCharsets.UTF_8)
        val ciphertext = cipher.doFinal(plaintext)
        plaintext.fill(0)
        return listOf(
            FORMAT_VERSION,
            Base64.encodeToString(cipher.iv, Base64.NO_WRAP),
            Base64.encodeToString(ciphertext, Base64.NO_WRAP),
        ).joinToString(":")
    }

    private fun decrypt(document: String, key: SecretKey): String {
        val parts = document.split(':')
        require(parts.size == 3 && parts[0] == FORMAT_VERSION) {
            "Unsupported Macksie Keystore secret format"
        }
        val nonce = Base64.decode(parts[1], Base64.NO_WRAP)
        require(nonce.size == 12) { "Invalid Macksie Keystore nonce" }
        val ciphertext = Base64.decode(parts[2], Base64.NO_WRAP)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, nonce))
        val plaintext = cipher.doFinal(ciphertext)
        return try {
            String(plaintext, StandardCharsets.UTF_8)
        } finally {
            plaintext.fill(0)
        }
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
        const val KEY_ALIAS = "macksie.device-keys.wrapper.v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val PREFERENCES = "macksie_protected_keys"
        const val WRAPPED_SECRET = "wrapped_core_key_secret"
        const val FORMAT_VERSION = "v1"
    }
}
