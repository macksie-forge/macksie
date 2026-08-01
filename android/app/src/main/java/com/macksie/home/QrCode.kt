package com.macksie.home

import android.graphics.Bitmap
import android.graphics.Color
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.MultiFormatWriter
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.BitMatrix
import com.google.zxing.common.HybridBinarizer
import org.json.JSONObject

/**
 * QR pairing payload shared by this app and (per `docs/KIN_APP_V1.md`) the
 * desktop app. Encoding a node's pairing window as a scannable QR is
 * equivalent to typing the six-digit code — the code is the secret, the URL
 * just says where to type it.
 */
object QrCode {

    /** The prefix that marks a Macksie pairing QR. */
    const val PAIR_PREFIX = "macksie-pair:"

    /** Builds a pairing payload for a remote node's URL + pairing code. */
    fun encodePairPayload(url: String, code: String): String {
        val normalized = url.trim().trimEnd('/')
        return PAIR_PREFIX + JSONObject()
            .put("url", normalized)
            .put("code", code.filter(Char::isDigit).take(6))
            .toString()
    }

    /** Parses a scanned pairing payload, returning `(url, code)`. */
    fun parsePairPayload(content: String): Pair<String, String>? {
        val json = if (content.startsWith(PAIR_PREFIX)) {
            content.removePrefix(PAIR_PREFIX)
        } else {
            content
        }

        return runCatching {
            val objectValue = JSONObject(json)
            val url = objectValue.getString("url").trimEnd('/')
            val code = objectValue.getString("code")

            require(url.startsWith("http://") || url.startsWith("https://"))
            require(code.length == 6)

            url to code
        }.getOrNull()
    }

    /** Renders [content] as a QR [Bitmap] (white on black), or null if too large. */
    fun encode(content: String, sizePx: Int = 512): Bitmap? {
        return runCatching {
            val hints = mapOf(
                com.google.zxing.EncodeHintType.MARGIN to 1,
                com.google.zxing.EncodeHintType.CHARACTER_SET to "UTF-8",
                com.google.zxing.EncodeHintType.ERROR_CORRECTION to "L",
            )

            val matrix: BitMatrix = MultiFormatWriter().encode(
                content,
                BarcodeFormat.QR_CODE,
                sizePx,
                sizePx,
                hints,
            )

            val pixels = IntArray(sizePx * sizePx)

            for (y in 0 until sizePx) {
                for (x in 0 until sizePx) {
                    pixels[y * sizePx + x] = if (matrix.get(x, y)) {
                        Color.BLACK
                    } else {
                        Color.WHITE
                    }
                }
            }

            Bitmap.createBitmap(pixels, sizePx, sizePx, Bitmap.Config.ARGB_8888)
        }.getOrNull()
    }

    /** Decodes a QR bitmap back to its string payload, or null if unreadable. */
    fun decode(bitmap: Bitmap): String? {
        return runCatching {
            val width = bitmap.width
            val height = bitmap.height

            val pixels = IntArray(width * height)
            bitmap.getPixels(pixels, 0, width, 0, 0, width, height)

            val source = RGBLuminanceSource(width, height, pixels)
            val binaryBitmap = BinaryBitmap(HybridBinarizer(source))

            val hints = mapOf(
                DecodeHintType.CHARACTER_SET to "UTF-8",
                DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
            )

            MultiFormatReader().apply {
                setHints(hints)
            }.decode(binaryBitmap).text
        }.getOrNull()
    }
}
