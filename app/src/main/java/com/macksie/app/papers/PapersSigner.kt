package com.macksie.app.papers

import android.util.Base64
import com.macksie.app.security.DeviceKeyManager

/**
 * The hand that signs an agreement (§4.2): this device's own
 * key — the same keypair the device made at activation, whose
 * public half the Core holds as one of the member's live
 * device keys. The Papers mint no second keypair: the sign
 * stands or falls on the activation key, exactly as the Core
 * checks it.
 *
 * The sign itself: the device key signs the 32 raw bytes of
 * the paper's text hash (the SHA-256 of the exact words) with
 * ECDSA P-256 over SHA-256. [DeviceKeyManager.sign] returns
 * the DER-encoded signature; it rides to the Core in base64,
 * beside the registered pubkey string, unchanged.
 */
interface PapersSigner {

    /** The base64 SPKI string this device registered at
     *  activation — the very string the Core checks the sign
     *  against. */
    fun pubkey(): String

    /** Sign a paper: [textHash] is the paper's hash in hex;
     *  the answer is the base64 DER sign over its 32 raw
     *  bytes. */
    fun sign(textHash: String): String
}

/** The device's own signer, over the activation keypair in
 *  the Android Keystore. */
class DevicePapersSigner : PapersSigner {

    override fun pubkey(): String {
        DeviceKeyManager.ensureKeyPair()
        return DeviceKeyManager.publicKeyBase64()
    }

    override fun sign(textHash: String): String {
        val bytes = PapersSigning.hashBytes(textHash)
            ?: error("This paper's hash does not read true.")
        DeviceKeyManager.ensureKeyPair()
        return Base64.encodeToString(DeviceKeyManager.sign(bytes), Base64.NO_WRAP)
    }
}
