package com.macksie.app.security

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature
import java.security.spec.ECGenParameterSpec

/**
 * Device binding (brief §4.4): at activation the app generates a
 * non-exportable EC keypair in Android Keystore. The server records the
 * public key as "the device"; refresh requests are signed over a server
 * nonce, so a copied refresh token is useless off-device.
 *
 * The v1 skeleton generates and exposes the key; the signing call is wired
 * when the real transport lands.
 */
object DeviceKeyManager {

    private const val KEYSTORE = "AndroidKeyStore"
    private const val DEVICE_ALIAS = "macksie.device.v1"

    private fun keyStore(): KeyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }

    fun ensureKeyPair() {
        val ks = keyStore()
        if (ks.containsAlias(DEVICE_ALIAS)) return
        val generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, KEYSTORE)
        generator.initialize(
            KeyGenParameterSpec.Builder(DEVICE_ALIAS, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .build()
        )
        generator.generateKeyPair()
    }

    /** Base64 (no wrap) of the X.509-encoded public key; sent to the server at activation. */
    fun publicKeyBase64(): String {
        val cert = keyStore().getCertificate(DEVICE_ALIAS)
            ?: error("Device keypair missing; call ensureKeyPair() first")
        return Base64.encodeToString(cert.publicKey.encoded, Base64.NO_WRAP)
    }

    /** Signs [challenge] (a server nonce) with the device key. Used by refresh. */
    fun sign(challenge: ByteArray): ByteArray {
        val entry = keyStore().getEntry(DEVICE_ALIAS, null) as KeyStore.PrivateKeyEntry
        return Signature.getInstance("SHA256withECDSA").run {
            initSign(entry.privateKey)
            update(challenge)
            sign()
        }
    }
}
