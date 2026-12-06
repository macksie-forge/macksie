package com.macksie.app.bank

import kotlin.math.abs

/**
 * A compact QR encoder, on-device and offline (run #14): the
 * Bank face renders the founder's Bitcoin address as a QR code
 * generated here from the address string — no library rides in
 * the build for this and no network call is made.
 *
 * Scope, honestly: byte mode, error-correction level M,
 * versions 1–6 (up to 106 data characters — a Bitcoin address,
 * or its `bitcoin:` URI, fits easily). The matrix follows the
 * standard: finder/timing/alignment patterns, BCH format
 * information, Reed–Solomon over GF(256), data interleaving,
 * and mask selection by the four penalty rules.
 */
object QrCode {

    /** The encoded matrix: true = dark module. Null when the
     *  text does not fit versions 1–6 at level M. */
    fun encode(text: String): Array<BooleanArray>? {
        val data = text.toByteArray(Charsets.UTF_8)
        val version = VERSIONS.firstOrNull { data.size <= it.dataCapacity } ?: return null
        val codewords = buildDataCodewords(data, version)
        val all = interleaveWithEc(codewords, version)
        return drawMatrix(all, version)
    }

    // ---- version table (level M) ----
    private class Version(
        val number: Int,
        val dataCapacity: Int,       // byte-mode capacity in characters
        val ecPerBlock: Int,
        val blockDataSizes: List<Int>, // data codewords per block
        val alignmentCentres: List<Int>,
        val remainderBits: Int,
    ) {
        val totalData: Int get() = blockDataSizes.sum()
        val size: Int get() = number * 4 + 17
    }

    private val VERSIONS = listOf(
        Version(1, 14, 10, listOf(16), emptyList(), 0),
        Version(2, 26, 16, listOf(28), listOf(6, 18), 7),
        Version(3, 42, 26, listOf(44), listOf(6, 22), 7),
        Version(4, 62, 18, listOf(32, 32), listOf(6, 26), 7),
        Version(5, 84, 24, listOf(43, 43), listOf(6, 30), 7),
        Version(6, 106, 16, listOf(27, 27, 28, 28), listOf(6, 34), 7),
    )

    // ---- data bit stream ----
    private fun buildDataCodewords(data: ByteArray, version: Version): IntArray {
        val capacityBits = version.totalData * 8
        val bits = mutableListOf<Boolean>()
        fun push(value: Int, count: Int) {
            for (i in count - 1 downTo 0) bits.add((value ushr i) and 1 == 1)
        }
        push(0b0100, 4)                 // byte mode
        push(data.size, 8)              // length (versions 1–9)
        for (b in data) push(b.toInt() and 0xFF, 8)
        val terminator = minOf(4, capacityBits - bits.size)
        repeat(terminator) { bits.add(false) }
        while (bits.size % 8 != 0) bits.add(false)
        val out = IntArray(version.totalData)
        for (i in out.indices) {
            var v = 0
            for (j in 0 until 8) {
                v = (v shl 1) or (if (bits.getOrElse(i * 8 + j) { false }) 1 else 0)
            }
            out[i] = v
        }
        var pad = 0xEC
        for (i in (bits.size / 8) until out.size) {
            out[i] = pad
            pad = if (pad == 0xEC) 0x11 else 0xEC
        }
        return out
    }

    // ---- Reed–Solomon over GF(256) ----
    private val GF_EXP = IntArray(512)
    private val GF_LOG = IntArray(256)

    init {
        var x = 1
        for (i in 0 until 255) {
            GF_EXP[i] = x
            GF_LOG[x] = i
            x = x shl 1
            if (x and 0x100 != 0) x = x xor 0x11D
        }
        for (i in 255 until 512) GF_EXP[i] = GF_EXP[i - 255]
    }

    private fun gfMul(a: Int, b: Int): Int =
        if (a == 0 || b == 0) 0 else GF_EXP[GF_LOG[a] + GF_LOG[b]]

    private fun rsGenerator(degree: Int): IntArray {
        var poly = intArrayOf(1)
        for (i in 0 until degree) {
            val next = IntArray(poly.size + 1)
            for (j in poly.indices) {
                next[j] = next[j] xor gfMul(poly[j], GF_EXP[i])
                next[j + 1] = next[j + 1] xor poly[j]
            }
            poly = next
        }
        return poly
    }

    private fun rsRemainder(data: IntArray, gen: IntArray): IntArray {
        // gen stands in ascending order (constant first, leading
        // 1 last); polynomial division wants the coefficients in
        // descending order with the leading 1 dropped.
        val divisor = gen.copyOfRange(0, gen.size - 1).reversedArray()
        val result = IntArray(divisor.size)
        for (b in data) {
            val factor = b xor result[0]
            result.copyInto(result, 0, 1, result.size)
            result[result.size - 1] = 0
            for (i in result.indices) {
                result[i] = result[i] xor gfMul(divisor[i], factor)
            }
        }
        return result
    }

    private fun interleaveWithEc(data: IntArray, version: Version): IntArray {
        val gen = rsGenerator(version.ecPerBlock)
        val blocks = mutableListOf<IntArray>()
        val ecBlocks = mutableListOf<IntArray>()
        var offset = 0
        for (size in version.blockDataSizes) {
            val block = data.copyOfRange(offset, offset + size)
            blocks.add(block)
            ecBlocks.add(rsRemainder(block, gen))
            offset += size
        }
        val out = mutableListOf<Int>()
        val maxBlock = version.blockDataSizes.max()
        for (i in 0 until maxBlock) {
            for (block in blocks) if (i < block.size) out.add(block[i])
        }
        for (i in 0 until version.ecPerBlock) {
            for (ec in ecBlocks) out.add(ec[i])
        }
        return out.toIntArray()
    }

    // ---- matrix drawing ----
    private fun drawMatrix(codewords: IntArray, version: Version): Array<BooleanArray> {
        val size = version.size
        val modules = Array(size) { BooleanArray(size) }
        val reserved = Array(size) { BooleanArray(size) }
        fun set(x: Int, y: Int, dark: Boolean) {
            if (x in 0 until size && y in 0 until size) {
                modules[y][x] = dark
                reserved[y][x] = true
            }
        }
        // Finder patterns + separators.
        for ((fx, fy) in listOf(0 to 0, size - 7 to 0, 0 to size - 7)) {
            for (dy in -1..7) for (dx in -1..7) {
                val dark = dx in 0..6 && dy in 0..6 &&
                    (dx == 0 || dx == 6 || dy == 0 || dy == 6 || (dx in 2..4 && dy in 2..4))
                set(fx + dx, fy + dy, dark)
            }
        }
        // Timing patterns.
        for (i in 8 until size - 8) {
            set(i, 6, i % 2 == 0)
            set(6, i, i % 2 == 0)
        }
        // Alignment patterns.
        for (cy in version.alignmentCentres) for (cx in version.alignmentCentres) {
            val nearFinder = (cx <= 8 && cy <= 8) || (cx >= size - 9 && cy <= 8) ||
                (cx <= 8 && cy >= size - 9)
            if (nearFinder) continue
            for (dy in -2..2) for (dx in -2..2) {
                set(cx + dx, cy + dy, maxOf(abs(dx), abs(dy)) != 1)
            }
        }
        // Dark module + format placeholders.
        set(8, size - 8, true)
        for (i in 0..8) {
            if (i != 6) { reserved[8][i] = true; reserved[i][8] = true }
        }
        for (i in 0 until 8) {
            reserved[8][size - 1 - i] = true
            reserved[size - 1 - i][8] = true
        }
        reserved[size - 8][8] = true

        // Data placement (zig-zag, before masking).
        val bits = mutableListOf<Boolean>()
        for (cw in codewords) for (i in 7 downTo 0) bits.add((cw ushr i) and 1 == 1)
        repeat(version.remainderBits) { bits.add(false) }
        var bitIndex = 0
        var upward = true
        var col = size - 1
        while (col >= 1) {
            if (col == 6) col--
            for (rowStep in 0 until size) {
                val y = if (upward) size - 1 - rowStep else rowStep
                for (dx in 0..1) {
                    val x = col - dx
                    if (!reserved[y][x] && bitIndex < bits.size) {
                        modules[y][x] = bits[bitIndex]
                        bitIndex++
                    }
                }
            }
            upward = !upward
            col -= 2
        }

        // Mask selection by penalty.
        var bestMask = 0
        var bestPenalty = Int.MAX_VALUE
        var best: Array<BooleanArray>? = null
        for (mask in 0 until 8) {
            val candidate = Array(size) { y -> BooleanArray(size) { x -> modules[y][x] } }
            for (y in 0 until size) for (x in 0 until size) {
                if (!reserved[y][x] && maskBit(mask, x, y)) candidate[y][x] = !candidate[y][x]
            }
            drawFormat(candidate, reserved, mask)
            val penalty = penalty(candidate)
            if (penalty < bestPenalty) {
                bestPenalty = penalty
                bestMask = mask
                best = candidate
            }
        }
        val result = best!!
        drawFormat(result, reserved, bestMask)
        return result
    }

    private fun maskBit(mask: Int, x: Int, y: Int): Boolean = when (mask) {
        0 -> (x + y) % 2 == 0
        1 -> y % 2 == 0
        2 -> x % 3 == 0
        3 -> (x + y) % 3 == 0
        4 -> (x / 3 + y / 2) % 2 == 0
        5 -> (x * y) % 2 + (x * y) % 3 == 0
        6 -> ((x * y) % 2 + (x * y) % 3) % 2 == 0
        else -> ((x + y) % 2 + (x * y) % 3) % 2 == 0
    }

    private fun drawFormat(m: Array<BooleanArray>, reserved: Array<BooleanArray>, mask: Int) {
        val size = m.size
        val data = (0b00 shl 3) or mask // level M indicator = 00
        var rem = data
        repeat(10) { rem = (rem shl 1) xor ((rem ushr 9) * 0x537) }
        val formatBits = ((data shl 10) or rem) xor 0x5412
        fun bit(i: Int) = (formatBits ushr i) and 1 == 1
        for (i in 0..5) m[i][8] = bit(i)
        m[7][8] = bit(6)
        m[8][8] = bit(7)
        m[8][7] = bit(8)
        for (i in 9..14) m[8][14 - i] = bit(i)
        for (i in 0..7) m[8][size - 1 - i] = bit(i)
        for (i in 8..14) m[size - 15 + i][8] = bit(i)
        m[size - 8][8] = true
        // Mark format cells reserved (they already are in the base map).
        for (i in 0..8) { reserved[8][i] = true; reserved[i][8] = true }
    }

    private fun penalty(m: Array<BooleanArray>): Int {
        val size = m.size
        var score = 0
        // Rule 1: runs of 5+.
        for (y in 0 until size) {
            var run = 1
            for (x in 1 until size) {
                if (m[y][x] == m[y][x - 1]) { run++; if (run == 5) score += 3 else if (run > 5) score++ }
                else run = 1
            }
        }
        for (x in 0 until size) {
            var run = 1
            for (y in 1 until size) {
                if (m[y][x] == m[y - 1][x]) { run++; if (run == 5) score += 3 else if (run > 5) score++ }
                else run = 1
            }
        }
        // Rule 2: 2x2 blocks.
        for (y in 0 until size - 1) for (x in 0 until size - 1) {
            if (m[y][x] == m[y][x + 1] && m[y][x] == m[y + 1][x] && m[y][x] == m[y + 1][x + 1]) score += 3
        }
        // Rule 3: finder-like patterns.
        val pattern = booleanArrayOf(true, false, true, true, true, false, true)
        fun hasPattern(line: BooleanArray, at: Int): Boolean {
            for (i in pattern.indices) if (line[at + i] != pattern[i]) return false
            val before = at >= 4 && (at - 4 until at).all { !line[it] }
            val after = at + 11 <= line.size && (at + 7 until at + 11).all { !line[it] }
            return before || after
        }
        for (y in 0 until size) {
            for (x in 0..size - 7) if (hasPattern(m[y], x)) score += 40
        }
        for (x in 0 until size) {
            val column = BooleanArray(size) { m[it][x] }
            for (y in 0..size - 7) if (hasPattern(column, y)) score += 40
        }
        // Rule 4: dark ratio.
        var dark = 0
        for (row in m) for (cell in row) if (cell) dark++
        val total = size * size
        val k = abs(dark * 20 - total * 10) / total
        score += k * 10
        return score
    }
}
