package com.macksie.app.beacon

import java.math.BigInteger
import java.security.MessageDigest

/**
 * Ed25519 (RFC 8032) and X25519 (RFC 7748) in plain Kotlin over
 * [BigInteger] field arithmetic — no JCE provider, no native code.
 *
 * The mesh protocol (core/src/mesh.rs) signs Beacon announcements with
 * the device keys from core/src/crypto.rs: an Ed25519 signing key and
 * an X25519 exchange key, both carried base64-standard on the wire.
 * Android's providers cannot be relied on for Ed25519 across the
 * supported API range (minSdk 26), so the phone carries its own
 * implementation, proven against the RFC test vectors and against a
 * real Core announcement captured off the LAN (see the unit tests).
 *
 * Honest limits: the scalar multiplication is a plain double-and-add,
 * not constant-time. These are presence keys — they say "a member is
 * near", they guard no vault and no money — and the announcement path
 * runs a handful of times a minute. If the beacon ever carries more
 * than presence, this file should be revisited.
 */
object Ed25519 {

    /** Field prime p = 2^255 − 19. */
    private val P: BigInteger = BigInteger.ONE.shiftLeft(255).subtract(BigInteger.valueOf(19))

    /** Group order L = 2^252 + 27742317777372353535851937790883648493. */
    private val L: BigInteger =
        BigInteger.ONE.shiftLeft(252).add(BigInteger("27742317777372353535851937790883648493"))

    /** Edwards curve constant d = −121665/121666 (mod p). */
    private val D: BigInteger = run {
        val numerator = BigInteger.valueOf(121665).negate()
        val denominator = BigInteger.valueOf(121666)
        mod(numerator.multiply(denominator.modInverse(P)))
    }

    /** sqrt(−1) mod p = 2^((p−1)/4). */
    private val I: BigInteger =
        BigInteger.TWO.modPow(P.subtract(BigInteger.ONE).shiftRight(2), P)

    private fun mod(x: BigInteger): BigInteger = x.mod(P)

    /** A point in extended coordinates (X, Y, Z, T) with x = X/Z, y = Y/Z, xy = T/Z. */
    private class Point(
        val x: BigInteger,
        val y: BigInteger,
        val z: BigInteger,
        val t: BigInteger,
    )

    private val NEUTRAL = Point(BigInteger.ZERO, BigInteger.ONE, BigInteger.ONE, BigInteger.ZERO)

    /** The base point B: y = 4/5, x the even root. */
    private val B: Point = run {
        val y = mod(BigInteger.valueOf(4).multiply(BigInteger.valueOf(5).modInverse(P)))
        val x = xFromY(y, 0) ?: error("base point must exist")
        Point(x, y, BigInteger.ONE, mod(x.multiply(y)))
    }

    private fun add(p: Point, q: Point): Point {
        val a = mod(p.y.subtract(p.x).multiply(q.y.subtract(q.x)))
        val b = mod(p.y.add(p.x).multiply(q.y.add(q.x)))
        val c = mod(BigInteger.TWO.multiply(D).multiply(p.t).multiply(q.t))
        val d2 = mod(BigInteger.TWO.multiply(p.z).multiply(q.z))
        val e = mod(b.subtract(a))
        val f = mod(d2.subtract(c))
        val g = mod(d2.add(c))
        val h = mod(b.add(a))
        return Point(mod(e.multiply(f)), mod(g.multiply(h)), mod(f.multiply(g)), mod(e.multiply(h)))
    }

    private fun double(p: Point): Point {
        val a = mod(p.x.multiply(p.x))
        val b = mod(p.y.multiply(p.y))
        val c = mod(BigInteger.TWO.multiply(p.z).multiply(p.z))
        val d = mod(a.negate())
        val e = mod(mod(p.x.add(p.y).multiply(p.x.add(p.y))).subtract(a).subtract(b))
        val g = mod(d.add(b))
        val f = mod(g.subtract(c))
        val h = mod(d.subtract(b))
        return Point(mod(e.multiply(f)), mod(g.multiply(h)), mod(f.multiply(g)), mod(e.multiply(h)))
    }

    /** [scalar]·point, double-and-add from the top bit. Scalar must be ≥ 0. */
    private fun multiply(point: Point, scalar: BigInteger): Point {
        var result = NEUTRAL
        for (bit in scalar.bitLength() - 1 downTo 0) {
            result = double(result)
            if (scalar.testBit(bit)) result = add(result, point)
        }
        return result
    }

    private fun pointsEqual(p: Point, q: Point): Boolean {
        val left = mod(p.x.multiply(q.z)).compareTo(mod(q.x.multiply(p.z))) == 0
        val right = mod(p.y.multiply(q.z)).compareTo(mod(q.y.multiply(p.z))) == 0
        return left && right
    }

    /** Encode a point: little-endian y with the sign of x in the top bit. */
    private fun encodePoint(point: Point): ByteArray {
        val zInv = point.z.modInverse(P)
        val x = mod(point.x.multiply(zInv))
        val y = mod(point.y.multiply(zInv))
        val bytes = littleEndian(y, 32)
        if (x.testBit(0)) bytes[31] = (bytes[31].toInt() or 0x80).toByte()
        return bytes
    }

    /** Recover x from y and a sign bit, or null when no such point exists. */
    private fun xFromY(y: BigInteger, sign: Int): BigInteger? {
        val y2 = mod(y.multiply(y))
        val numerator = mod(y2.subtract(BigInteger.ONE))
        val denominator = mod(D.multiply(y2).add(BigInteger.ONE))
        val xx = mod(numerator.multiply(denominator.modInverse(P)))
        var x = xx.modPow(P.add(BigInteger.valueOf(3)).shiftRight(3), P)
        if (mod(x.multiply(x)).compareTo(xx) != 0) x = mod(x.multiply(I))
        if (mod(x.multiply(x)).compareTo(xx) != 0) return null
        if (x.signum() == 0 && sign == 1) return null
        if (x.testBit(0) != (sign == 1)) x = P.subtract(x)
        return x
    }

    /** Decode a 32-byte compressed point, or null when it is not a valid encoding. */
    private fun decodePoint(bytes: ByteArray): Point? {
        if (bytes.size != 32) return null
        val sign = (bytes[31].toInt() shr 7) and 1
        val yBytes = bytes.copyOf()
        yBytes[31] = (yBytes[31].toInt() and 0x7f).toByte()
        val y = littleEndianToBigInteger(yBytes)
        if (y >= P) return null // canonical encodings only, as ed25519-dalek enforces
        val x = xFromY(y, sign) ?: return null
        return Point(x, y, BigInteger.ONE, mod(x.multiply(y)))
    }

    private fun sha512(data: ByteArray): ByteArray =
        MessageDigest.getInstance("SHA-512").digest(data)

    private fun littleEndian(value: BigInteger, length: Int): ByteArray {
        val raw = value.toByteArray() // big-endian, two's complement
        val out = ByteArray(length)
        for (i in 0 until length) {
            val src = raw.size - 1 - i
            out[i] = if (src >= 0) raw[src] else 0
        }
        return out
    }

    private fun littleEndianToBigInteger(bytes: ByteArray): BigInteger {
        val reversed = ByteArray(bytes.size)
        for (i in bytes.indices) reversed[i] = bytes[bytes.size - 1 - i]
        return BigInteger(1, reversed)
    }

    /** The clamped scalar and nonce prefix derived from a 32-byte seed (RFC 8032 §5.1.5). */
    private fun expandSeed(seed: ByteArray): Pair<BigInteger, ByteArray> {
        require(seed.size == 32) { "Ed25519 seed must be 32 bytes" }
        val h = sha512(seed)
        val a = h.copyOfRange(0, 32)
        a[0] = (a[0].toInt() and 248).toByte()
        a[31] = (a[31].toInt() and 127).toByte()
        a[31] = (a[31].toInt() or 64).toByte()
        return littleEndianToBigInteger(a) to h.copyOfRange(32, 64)
    }

    private fun hashModL(data: ByteArray): BigInteger =
        littleEndianToBigInteger(sha512(data)).mod(L)

    /** The 32-byte public key for a 32-byte seed. */
    fun publicKey(seed: ByteArray): ByteArray {
        val (a, _) = expandSeed(seed)
        return encodePoint(multiply(B, a))
    }

    /** Signs [message] with the keypair derived from [seed]; returns the 64-byte signature. */
    fun sign(seed: ByteArray, message: ByteArray): ByteArray {
        val (a, prefix) = expandSeed(seed)
        val publicKey = encodePoint(multiply(B, a))
        val r = hashModL(prefix + message)
        val rEncoded = encodePoint(multiply(B, r))
        val k = hashModL(rEncoded + publicKey + message)
        val s = r.add(k.multiply(a)).mod(L)
        return rEncoded + littleEndian(s, 32)
    }

    /**
     * Verifies [signature] over [message] for [publicKey], in the shape
     * ed25519-dalek's `verify_strict` demands of the Core: both points
     * must decode canonically and S must be below the group order.
     */
    fun verify(publicKey: ByteArray, message: ByteArray, signature: ByteArray): Boolean {
        if (publicKey.size != 32 || signature.size != 64) return false
        val aPoint = decodePoint(publicKey) ?: return false
        val rEncoded = signature.copyOfRange(0, 32)
        val rPoint = decodePoint(rEncoded) ?: return false
        val s = littleEndianToBigInteger(signature.copyOfRange(32, 64))
        if (s >= L) return false
        val k = hashModL(rEncoded + publicKey + message)
        val left = multiply(B, s)
        val right = add(rPoint, multiply(aPoint, k))
        return pointsEqual(left, right)
    }
}

/** X25519 (RFC 7748): the exchange half of the device keys. */
object X25519 {

    private val P: BigInteger = BigInteger.ONE.shiftLeft(255).subtract(BigInteger.valueOf(19))
    private const val A24: Long = 121665

    private fun decodeLittleEndian(bytes: ByteArray): BigInteger {
        val reversed = ByteArray(bytes.size)
        for (i in bytes.indices) reversed[i] = bytes[bytes.size - 1 - i]
        return BigInteger(1, reversed)
    }

    private fun encodeLittleEndian(value: BigInteger): ByteArray {
        val raw = value.toByteArray()
        val out = ByteArray(32)
        for (i in 0 until 32) {
            val src = raw.size - 1 - i
            out[i] = if (src >= 0) raw[src] else 0
        }
        return out
    }

    private fun clamp(privateKey: ByteArray): ByteArray {
        val k = privateKey.copyOf()
        k[0] = (k[0].toInt() and 248).toByte()
        k[31] = (k[31].toInt() and 127).toByte()
        k[31] = (k[31].toInt() or 64).toByte()
        return k
    }

    /** The raw RFC 7748 function: X25519(private, u-coordinate). */
    fun x25519(privateKey: ByteArray, uCoordinate: ByteArray): ByteArray {
        require(privateKey.size == 32 && uCoordinate.size == 32) {
            "X25519 inputs must be 32 bytes"
        }
        val scalar = decodeLittleEndian(clamp(privateKey))
        val uBytes = uCoordinate.copyOf()
        uBytes[31] = (uBytes[31].toInt() and 0x7f).toByte()
        val x1 = decodeLittleEndian(uBytes)
        var x2 = BigInteger.ONE
        var z2 = BigInteger.ZERO
        var x3 = x1
        var z3 = BigInteger.ONE
        var swap = 0
        val a24 = BigInteger.valueOf(A24)

        fun mod(x: BigInteger): BigInteger = x.mod(P)
        fun conditionalSwap(a: BigInteger, b: BigInteger, swapBit: Int): Pair<BigInteger, BigInteger> =
            if (swapBit == 1) b to a else a to b

        for (t in 254 downTo 0) {
            val bit = if (scalar.testBit(t)) 1 else 0
            swap = swap xor bit
            val swapped2 = conditionalSwap(x2, x3, swap); x2 = swapped2.first; x3 = swapped2.second
            val swapped3 = conditionalSwap(z2, z3, swap); z2 = swapped3.first; z3 = swapped3.second
            swap = bit

            val a = mod(x2.add(z2))
            val aa = mod(a.multiply(a))
            val b = mod(x2.subtract(z2))
            val bb = mod(b.multiply(b))
            val e = mod(aa.subtract(bb))
            val c = mod(x3.add(z3))
            val d = mod(x3.subtract(z3))
            val da = mod(d.multiply(a))
            val cb = mod(c.multiply(b))
            x3 = mod(mod(da.add(cb)).multiply(da.add(cb)))
            z3 = mod(x1.multiply(mod(mod(da.subtract(cb)).multiply(da.subtract(cb)))))
            x2 = mod(aa.multiply(bb))
            z2 = mod(e.multiply(mod(aa.add(mod(a24.multiply(e))))))
        }
        val swapped2 = conditionalSwap(x2, x3, swap); x2 = swapped2.first
        val swapped3 = conditionalSwap(z2, z3, swap); z2 = swapped3.first
        return encodeLittleEndian(mod(x2.multiply(z2.modInverse(P))))
    }

    /** This device's exchange public key: X25519(private, basepoint 9). */
    fun publicKey(privateKey: ByteArray): ByteArray {
        val basepoint = ByteArray(32)
        basepoint[0] = 9
        return x25519(privateKey, basepoint)
    }
}
