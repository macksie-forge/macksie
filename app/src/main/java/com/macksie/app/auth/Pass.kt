package com.macksie.app.auth

import org.json.JSONObject

/**
 * A Macksie pass, read from a `.macksie-pass` file or the link form
 * (`macksie://pass#…`, `https://macksie.com/pass#…`). Mirrors the
 * desktop's `passfile.js` exactly: same limits, same refusals, same
 * words. A pass holds a secret, so nothing here logs it, keeps it, or
 * repeats it in an error, and anything odd is refused whole.
 */
class Pass(
    val seat: String,
    val secret: String,
    val expiresAtMillis: Long,
) {
    /** Never prints the secret. */
    override fun toString(): String = "Pass(seat=$seat)"

    class NotRead(message: String) : Exception(message)

    companion object {
        const val MAX_BYTES = 4096
        const val NOT_A_PASS = "That is not a Macksie pass."
        const val OUT_OF_DATE = "This pass is out of date. Ask for a new one."

        private val LINK_PREFIXES = listOf("macksie://pass#", "https://macksie.com/pass#")
        private val SEAT = Regex("^[^\\s<>\"'&]{1,64}$")
        private val SECRET = Regex("^[A-Za-z0-9_-]{20,128}$")

        /** Decodes the link form; plain text passes through unchanged. */
        private fun decodeLink(text: String): String {
            val prefix = LINK_PREFIXES.firstOrNull { text.startsWith(it) } ?: return text
            val body = text.removePrefix(prefix)
            return String(java.util.Base64.getUrlDecoder().decode(body), Charsets.UTF_8)
        }

        /** Reads a pass or throws [NotRead] with a plain sentence. */
        fun parse(input: String?, nowMillis: Long = System.currentTimeMillis()): Pass {
            val data = try {
                val text = (input ?: "").trim()
                if (text.isEmpty() || text.length > MAX_BYTES * 2) throw IllegalArgumentException()
                JSONObject(decodeLink(text))
            } catch (e: Exception) {
                throw NotRead(NOT_A_PASS)
            }
            val seat = data.optString("seat", "")
            val secret = data.optString("secret", "")
            val expires = data.optDouble("expires", Double.NaN)
            val good = data.optInt("v", -1) == 1 &&
                data.opt("seat") is String && SEAT.matches(seat) &&
                data.opt("secret") is String && SECRET.matches(secret) &&
                !expires.isNaN() && !expires.isInfinite()
            if (!good) throw NotRead(NOT_A_PASS)
            val expiresMillis = (expires * 1000).toLong()
            if (expiresMillis <= nowMillis) throw NotRead(OUT_OF_DATE)
            return Pass(seat, secret, expiresMillis)
        }
    }
}
