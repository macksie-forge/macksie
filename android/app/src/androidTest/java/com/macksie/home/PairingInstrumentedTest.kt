package com.macksie.home

import android.content.Context
import android.util.Base64
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.security.KeyFactory
import java.security.Signature
import java.security.spec.X509EncodedKeySpec
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PairingInstrumentedTest {
    private val instrumentation =
        InstrumentationRegistry.getInstrumentation()

    private val context: Context
        get() = instrumentation.targetContext

    private fun freshDevice(): DeviceIdentity {
        context.getSharedPreferences(
            "macksie_android_device",
            Context.MODE_PRIVATE,
        ).edit().clear().commit()

        return DeviceIdentity(context)
    }

    @Test
    fun generatedKeyPairSignsAndVerifies() {
        val device = freshDevice()
        val message = "macksie-keypair-self-test".toByteArray()

        val rawPublicKey = Base64.decode(
            device.publicKeyBase64(),
            Base64.NO_WRAP,
        )

        assertEquals(32, rawPublicKey.size)

        val x509Prefix = byteArrayOf(
            0x30, 0x2A, 0x30, 0x05, 0x06, 0x03,
            0x2B, 0x65, 0x70, 0x03, 0x21, 0x00,
        )

        val encodedPublicKey = x509Prefix + rawPublicKey

        val publicKey = KeyFactory
            .getInstance("Ed25519")
            .generatePublic(X509EncodedKeySpec(encodedPublicKey))

        val verifier = Signature.getInstance("Ed25519")
        verifier.initVerify(publicKey)
        verifier.update(message)

        val signature = Base64.decode(
            device.sign(message),
            Base64.NO_WRAP,
        )

        assertTrue(
            "Stored Android private and public keys do not match",
            verifier.verify(signature),
        )
    }

    @Test
    fun pairsWithRunningMacksieCore() = runBlocking {
        val arguments = InstrumentationRegistry.getArguments()

        val baseUrl = arguments.getString("baseUrl")
            ?: error("Missing instrumentation argument: baseUrl")

        val pairingCode = arguments.getString("pairingCode")
            ?: error("Missing instrumentation argument: pairingCode")

        val device = freshDevice()
        val client = MacksieClient(baseUrl, device)

        val core = client.connect()
        val trusted = client.pair(pairingCode)

        assertEquals(core.identity, trusted.identity)
        assertEquals(device.deviceId, trusted.deviceId)
        assertEquals(device.deviceName, trusted.deviceName)
        assertEquals("android", trusted.deviceType)
        assertEquals(core.identity, device.pairedIdentity)
    }
}
