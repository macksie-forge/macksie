package com.macksie.app.beacon

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Base64

/**
 * The beacon codec against the Core's own wire format. The centre of
 * the proof is a REAL announcement: captured on the LAN on 2026-11-28
 * from a Core running on minidesk (identity scarlett.macksie.local,
 * the production binary), broadcast to 255.255.255.255:47331 and
 * recorded byte for byte on megadesk. If the phone can decode it
 * field for field and verify its ed25519-dalek signature, the phone
 * speaks the Core's language — no lookalike format.
 */
class BeaconCodecTest {

    private fun capturedDatagram(): ByteArray {
        val stream = javaClass.getResourceAsStream("/beacon/core-announcement-v3.b64")
            ?: error("captured packet resource missing")
        val base64 = stream.readBytes().toString(Charsets.UTF_8).trim()
        return Base64.getDecoder().decode(base64)
    }

    @Test
    fun capturedCorePacketDecodesFieldForField() {
        val announcement = BeaconCodec.decode(capturedDatagram())
        assertNotNull(announcement)
        announcement!!
        assertEquals(3, announcement.protocolVersion)
        assertEquals("scarlett.macksie.local", announcement.identity)
        assertEquals("06a55382-755d-42d2-9fbc-805124281285", announcement.deviceId)
        assertEquals("zI4Cwfo/9GZ7/9m+W2gsNZ9AUsDTm/WNBPPOXZ7cxy4=", announcement.publicKey)
        assertEquals("o3xIKyeVaJfV5PRD9Kiy4RDwmIauKFa1nstivr2X41A=", announcement.exchangePublicKey)
        assertEquals(17352, announcement.httpPort)
        assertEquals(47332, announcement.relayPort)
        assertEquals(
            "43675cc2e5071b5a2befa56ca86028c2a6eb0265e9fe4858442a4cc6ee4222c7",
            announcement.tlsCertificateSha256,
        )
        assertEquals(1795908134L, announcement.announcedAtUnix)
        assertEquals(
            "tcLJC74504zguPCVq6HLtk6PwptA87pcs19sdelaPDnfRRr4lCG+ygIinUGlmg/E6JO7+BcR1X2SyDhEdy1lCg==",
            announcement.signature,
        )
    }

    @Test
    fun capturedCorePacketVerifies() {
        val announcement = BeaconCodec.decode(capturedDatagram())!!
        assertNull(BeaconCodec.validate(announcement))
        assertTrue(BeaconCodec.verify(announcement))
    }

    @Test
    fun capturedCorePacketReencodesByteForByte() {
        val datagram = capturedDatagram()
        val announcement = BeaconCodec.decode(datagram)!!
        assertTrue(datagram.contentEquals(BeaconCodec.encode(announcement)))
    }

    @Test
    fun tamperedPacketIsRefused() {
        val announcement = BeaconCodec.decode(capturedDatagram())!!
        val forged = announcement.copy(identity = "mallory.macksie.local")
        assertFalse(BeaconCodec.verify(forged))
        val moved = announcement.copy(httpPort = 9999)
        assertFalse(BeaconCodec.verify(moved))
    }

    private fun testKeys(): BeaconIdentityKeys = BeaconIdentityKeys(
        signingSeed = ByteArray(32) { it.toByte() },
        exchangePrivate = ByteArray(32) { 0xA5.toByte() },
    )

    @Test
    fun phoneAnnouncementRoundTripsAndVerifies() {
        val built = BeaconCodec.buildAnnouncement(
            identity = "testphone",
            deviceId = "beacon-proof-device",
            httpPort = 0,
            relayPort = BeaconCodec.RELAY_PORT,
            tlsCertificateSha256 = null,
            keys = testKeys(),
            announcedAtUnix = 1795908200,
        )
        assertEquals(3, built.protocolVersion)
        val decoded = BeaconCodec.decode(BeaconCodec.encode(built))
        assertEquals(built, decoded)
        assertTrue(BeaconCodec.verify(built))
    }

    @Test
    fun v1AnnouncementVerifiesAndDefaultsApply() {
        // A v1 packet as an older Core would send it: no relay_port,
        // no tls field on the wire at all.
        val keys = testKeys()
        val unsigned = MeshAnnouncement(
            protocolVersion = 1,
            identity = "elder.macksie.local",
            deviceId = "elder-device",
            publicKey = keys.publicKeyBase64(),
            exchangePublicKey = keys.exchangePublicKeyBase64(),
            httpPort = 7332,
            relayPort = 0,
            tlsCertificateSha256 = null,
            announcedAtUnix = 1795900000,
            signature = "",
        )
        val proof = BeaconCodec.proofBytes(unsigned)!!
        val signature = Base64.getEncoder().encodeToString(Ed25519.sign(keys.signingSeed, proof))
        val signed = unsigned.copy(signature = signature)
        assertTrue(BeaconCodec.verify(signed))

        val wire = (
            "{\"protocol_version\":1,\"identity\":\"elder.macksie.local\"," +
                "\"device_id\":\"elder-device\",\"public_key\":\"${signed.publicKey}\"," +
                "\"exchange_public_key\":\"${signed.exchangePublicKey}\",\"http_port\":7332," +
                "\"announced_at_unix\":1795900000,\"signature\":\"$signature\"}"
            ).toByteArray(Charsets.UTF_8)
        val decoded = BeaconCodec.decode(wire)
        assertNotNull(decoded)
        assertEquals(0, decoded!!.relayPort)
        assertNull(decoded.tlsCertificateSha256)
        assertTrue(BeaconCodec.verify(decoded))
    }

    @Test
    fun malformedAndImpossiblePacketsAreRefused() {
        assertNull(BeaconCodec.decode("not json".toByteArray(Charsets.UTF_8)))
        assertNull(BeaconCodec.decode(ByteArray(0)))
        assertNull(BeaconCodec.decode("{}".toByteArray(Charsets.UTF_8)))

        val built = BeaconCodec.buildAnnouncement(
            identity = "testphone",
            deviceId = "beacon-proof-device",
            httpPort = 0,
            relayPort = BeaconCodec.RELAY_PORT,
            tlsCertificateSha256 = null,
            keys = testKeys(),
            announcedAtUnix = 1795908200,
        )
        // Version from the future.
        assertNotNull(BeaconCodec.validate(built.copy(protocolVersion = 4)))
        assertFalse(BeaconCodec.verify(built.copy(protocolVersion = 4)))
        // v3 with a dead relay port is invalid to the Core.
        assertNotNull(BeaconCodec.validate(built.copy(relayPort = 0)))
        // v1 must not carry a fingerprint; v2 must.
        val fingerprint = "ab".repeat(32)
        assertNotNull(
            BeaconCodec.validate(built.copy(protocolVersion = 1, tlsCertificateSha256 = fingerprint))
        )
        assertNotNull(
            BeaconCodec.validate(built.copy(protocolVersion = 2, tlsCertificateSha256 = null))
        )
        // A fingerprint that is not 64 lowercase hex chars.
        assertNotNull(
            BeaconCodec.validate(built.copy(tlsCertificateSha256 = "AB".repeat(32)))
        )
        // Keys and signatures of the wrong size.
        assertNotNull(BeaconCodec.validate(built.copy(publicKey = "AAAA")))
        assertNotNull(BeaconCodec.validate(built.copy(signature = "AAAA")))
        assertNotNull(BeaconCodec.validate(built.copy(publicKey = "!!!not-base64!!!")))
    }

    /**
     * The interop harness: always writes this phone's announcement —
     * built and signed by this codec, with the fixed proof keys — to
     * build/beacon-emit/, where the LAN proof driver picks it up and
     * broadcasts it at a real Core. Deterministic on purpose: the
     * driver knows the expected identity, device, and public keys.
     */
    @Test
    fun emitPhoneAnnouncementForLanProof() {
        val announcement = BeaconCodec.buildAnnouncement(
            identity = "testphone",
            deviceId = "beacon-proof-device",
            httpPort = 0,
            relayPort = BeaconCodec.RELAY_PORT,
            tlsCertificateSha256 = null,
            keys = testKeys(),
            announcedAtUnix = System.currentTimeMillis() / 1000,
        )
        val dir = File("build/beacon-emit")
        dir.mkdirs()
        File(dir, "phone-announcement.bin").writeBytes(BeaconCodec.encode(announcement))
        File(dir, "phone-announcement.json").writeText(
            String(BeaconCodec.encode(announcement), Charsets.UTF_8)
        )
    }
}
