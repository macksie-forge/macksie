package com.macksie.app.beacon

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The pure-Kotlin Ed25519/X25519 against reference values produced by
 * Python's `cryptography` package (OpenSSL) on megadesk, plus
 * round-trips. The mesh interop proof against ed25519-dalek itself
 * lives in [BeaconCodecTest] (a real Core packet) — these vectors pin
 * the arithmetic so a regression names its own layer.
 */
class Ed25519Test {

    private fun hex(text: String): ByteArray {
        require(text.length % 2 == 0)
        return ByteArray(text.length / 2) {
            text.substring(it * 2, it * 2 + 2).toInt(16).toByte()
        }
    }

    @Test
    fun publicKeyMatchesReference() {
        val seed = ByteArray(32) { it.toByte() }
        assertArrayEquals(
            hex("03a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b8"),
            Ed25519.publicKey(seed),
        )
        val seed2 = ByteArray(32) { 0xFF.toByte() }
        assertArrayEquals(
            hex("76a1592044a6e4f511265bca73a604d90b0529d1df602be30a19a9257660d1f5"),
            Ed25519.publicKey(seed2),
        )
    }

    @Test
    fun signatureMatchesReference() {
        val seed = ByteArray(32) { it.toByte() }
        val signature = Ed25519.sign(seed, "the beacon speaks".toByteArray(Charsets.UTF_8))
        assertArrayEquals(
            hex(
                "68d746e68e3f96f41f2d4d784eeb911c33d1cf4309583d58698407ad87928af4" +
                    "677dbe80d13c0cef75a1bd7aaaf957ff3c97536d98f8ed4e4e78aa39ce443805"
            ),
            signature,
        )
        val seed2 = ByteArray(32) { 0xFF.toByte() }
        val emptySignature = Ed25519.sign(seed2, ByteArray(0))
        assertArrayEquals(
            hex(
                "ee00ac6e44a6a43bc3a701c137b467473e32a4bed47d3293fe6186fe9868c7d2" +
                    "54024f65ffa552487bdbd34aaccd1e82c1a20a191d183dbb64c3523cccd89c0f"
            ),
            emptySignature,
        )
    }

    @Test
    fun verifyAcceptsOwnAndRefusesTampering() {
        val seed = ByteArray(32) { (it * 7 + 1).toByte() }
        val publicKey = Ed25519.publicKey(seed)
        val message = "{\"protocol_version\":3}".toByteArray(Charsets.UTF_8)
        val signature = Ed25519.sign(seed, message)
        assertTrue(Ed25519.verify(publicKey, message, signature))

        val tampered = message.copyOf()
        tampered[2] = 'x'.code.toByte()
        assertFalse(Ed25519.verify(publicKey, tampered, signature))

        val otherKey = Ed25519.publicKey(ByteArray(32) { (it * 3).toByte() })
        assertFalse(Ed25519.verify(otherKey, message, signature))

        val badSignature = signature.copyOf()
        badSignature[10] = (badSignature[10] + 1).toByte()
        assertFalse(Ed25519.verify(publicKey, message, badSignature))
    }

    @Test
    fun x25519MatchesReference() {
        val aPrivate = ByteArray(32) { it.toByte() }
        val bPrivate = ByteArray(32) { 0xA5.toByte() }
        val aPublic = X25519.publicKey(aPrivate)
        val bPublic = X25519.publicKey(bPrivate)
        assertArrayEquals(
            hex("8f40c5adb68f25624ae5b214ea767a6ec94d829d3d7b5e1ad1ba6f3e2138285f"),
            aPublic,
        )
        assertArrayEquals(
            hex("5fef13fc76023a9ee6ded987b6aa93958cdc2097ef9fc845d5319c9ca100d35e"),
            bPublic,
        )
        val shared = hex("ca2b28ffb0f7616f61f1997fb26df76e0259ac4084ab8e2c2604840906f02103")
        assertArrayEquals(shared, X25519.x25519(aPrivate, bPublic))
        assertArrayEquals(shared, X25519.x25519(bPrivate, aPublic))
    }
}
